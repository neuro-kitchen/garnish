//! garnish's engine in a browser worker: what `garnish serve` is to a page served by a server,
//! this is to a page that runs alone (GitHub Pages). A dedicated web worker, a module of its own
//! built without threads, so the `File`s the user picked stay on its one thread (as dsp-kitchen's
//! and lucem's engines).
//!
//! - **Files.** The page hands over what the user picked (`{path, file}`); a table is read whole
//!   when it is first opened (the worker's `FileReaderSync`), from its bytes (garnish-io: CSV, TSV,
//!   Parquet, Arrow IPC, JSON). Nothing is uploaded; a save downloads.
//! - **Helpers** (kitchen-web's, as dsp-kitchen's overview helpers): workers on the device's other
//!   cores, each with `garnish-table-helper`, read the picked tables ahead of their opening and
//!   hand them back as Arrow IPC; a table no helper read yet is read when it is opened.
//! - **Calls.** The same as a server's ([`answers`]): `table.open`, `table.range` (rows on
//!   screen, as Arrow IPC), `table.close`, and garnish's `app.call`s (a view drawn as a scene, its
//!   checks, a figure as SVG). Ops that need Python or the GPU are a server's or the desktop app's.
//! - **Engine.** kitchen-table's Arrow engine (Polars does not build for a browser).

pub mod answers;

#[cfg(target_family = "wasm")]
mod worker {
    use std::cell::RefCell;
    use std::collections::{BTreeMap, HashMap, VecDeque};
    use std::sync::{Arc, Mutex};

    use garnish_core::Table;
    use garnish_core::compute::ComputeTarget;
    use garnish_service::{Files, Service};
    use wasm_bindgen::prelude::*;

    /// Runs the module's static constructors once, right after loading (else the linker wraps
    /// every export to run them on each call: dsp-kitchen's engine measured seconds per request).
    #[unsafe(no_mangle)]
    pub extern "C" fn _initialize() {
        unsafe extern "C" {
            fn __wasm_call_ctors();
        }
        // SAFETY: called once, before anything else in the module runs
        unsafe { __wasm_call_ctors() }
    }

    /// A picked file. SAFETY of Send/Sync: this module is built without threads (no shared memory),
    /// so its one thread is the worker's and the browser object never leaves it.
    struct Picked(web_sys::File);
    unsafe impl Send for Picked {}
    unsafe impl Sync for Picked {}

    impl Picked {
        fn bytes(&self) -> Result<Vec<u8>, String> {
            let fail = |e: JsValue| format!("{}: {e:?}", self.0.name());
            let buffer = web_sys::FileReaderSync::new().map_err(fail)?.read_as_array_buffer(&self.0).map_err(fail)?;
            Ok(js_sys::Uint8Array::new(&buffer).to_vec())
        }
    }

    /// The files the page picked, and the tables saved in this tab (kept in memory; the page
    /// downloads them).
    #[derive(Default)]
    struct PickedFiles {
        picked: Mutex<BTreeMap<String, Picked>>,
        written: Mutex<BTreeMap<String, Table>>,
        /// Tables the helpers read ahead (taken when opened).
        ahead: Mutex<BTreeMap<String, Table>>,
    }

    /// Tables a helper reads ahead: those of at most this many bytes (a larger one is read when
    /// opened, so memory holds one copy of it).
    const AHEAD_MAX_BYTES: f64 = 256.0 * 1024.0 * 1024.0;

    /// Whether `path` names a table garnish reads.
    fn is_table(path: &str) -> bool {
        let ext = path.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        matches!(ext.as_str(), "csv" | "tsv" | "parquet" | "arrow" | "ipc" | "feather" | "json" | "ndjson" | "jsonl")
    }

    /// Picked tables waiting for a helper, and those handed out.
    #[derive(Default)]
    struct Ahead {
        queue: VecDeque<String>,
        out: HashMap<u32, String>,
        next: u32,
    }

    impl Files for PickedFiles {
        fn read(&self, path: &str) -> Result<Table, String> {
            if let Some(t) = self.written.lock().unwrap_or_else(|e| e.into_inner()).get(path) {
                return Ok(t.clone());
            }
            if let Some(t) = self.ahead.lock().unwrap_or_else(|e| e.into_inner()).remove(path) {
                return Ok(t);
            }
            let bytes = self
                .picked
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(path)
                .ok_or_else(|| format!("{path} was not picked"))?
                .bytes()?;
            garnish_io::from_bytes(path, &bytes).map_err(|e| format!("{path}: {e}"))
        }

        fn write(&self, table: &Table, path: &str) -> Result<String, String> {
            self.written.lock().unwrap_or_else(|e| e.into_inner()).insert(path.into(), table.clone());
            Ok(path.into())
        }

        fn save(&self, table: &Table, path: &str, raw: Option<&str>) -> Result<(), String> {
            let taken = Some(path) == raw
                || self.picked.lock().unwrap_or_else(|e| e.into_inner()).contains_key(path)
                || self.written.lock().unwrap_or_else(|e| e.into_inner()).contains_key(path);
            if taken {
                return Err(format!("{path} is there: choose another name (raw is never written)"));
            }
            self.write(table, path).map(|_| ())
        }
    }

    /// The engine of one page.
    #[wasm_bindgen]
    pub struct Engine {
        files: Arc<PickedFiles>,
        service: Service,
        ahead: RefCell<Ahead>,
    }

    impl Default for Engine {
        fn default() -> Self {
            Self::new()
        }
    }

    #[wasm_bindgen]
    impl Engine {
        #[wasm_bindgen(constructor)]
        pub fn new() -> Engine {
            garnish_core::init();
            std::panic::set_hook(Box::new(|info| console_error(&format!("garnish engine panicked: {info}"))));
            let files = Arc::new(PickedFiles::default());
            Engine { service: Service::new(files.clone(), ComputeTarget::Cpu), files, ahead: Default::default() }
        }

        /// kitchen-web's worker asks once, at start: `""` when everything runs here, else what
        /// does not.
        pub fn ready(&self) -> js_sys::Promise {
            js_sys::Promise::resolve(&JsValue::from_str(
                "ops with Python or the GPU need `garnish serve` or the desktop app",
            ))
        }

        /// Files the user picked (`[{path, file}]`), added to the earlier ones.
        pub fn set_files(&self, files: js_sys::Array) {
            let mut picked = self.files.picked.lock().unwrap_or_else(|e| e.into_inner());
            for entry in files.iter() {
                let path = js_sys::Reflect::get(&entry, &"path".into()).ok().and_then(|p| p.as_string());
                let file =
                    js_sys::Reflect::get(&entry, &"file".into()).ok().and_then(|f| f.dyn_into::<web_sys::File>().ok());
                if let (Some(path), Some(file)) = (path, file) {
                    // A new file of this path: what a helper read of the old one is stale
                    self.files.ahead.lock().unwrap_or_else(|e| e.into_inner()).remove(&path);
                    let mut ahead = self.ahead.borrow_mut();
                    if is_table(&path) && file.size() <= AHEAD_MAX_BYTES && !ahead.queue.contains(&path) {
                        ahead.queue.push_back(path.clone());
                    }
                    picked.insert(path, Picked(file));
                }
            }
        }

        /// The helper module kitchen-web's helpers load (relative to `helper-worker.js`, next to
        /// this engine): `garnish-table-helper`, which reads tables.
        pub fn helper_module(&self) -> String {
            "../helper/garnish_table_helper.js".into()
        }

        /// The next picked table for a helper to read: `{id, path, file}`, or `undefined`.
        pub fn helper_next(&self) -> JsValue {
            let picked = self.files.picked.lock().unwrap_or_else(|e| e.into_inner());
            let mut ahead = self.ahead.borrow_mut();
            while let Some(path) = ahead.queue.pop_front() {
                let Some(file) = picked.get(&path) else { continue };
                ahead.next = ahead.next.wrapping_add(1);
                let id = ahead.next;
                ahead.out.insert(id, path.clone());
                let unit = js_sys::Object::new();
                let _ = js_sys::Reflect::set(&unit, &"id".into(), &id.into());
                let _ = js_sys::Reflect::set(&unit, &"path".into(), &path.into());
                let _ = js_sys::Reflect::set(&unit, &"file".into(), &file.0.clone().into());
                return unit.into();
            }
            JsValue::UNDEFINED
        }

        /// A helper's table `id`, as Arrow IPC: kept until it is opened.
        pub fn helper_put(&self, id: u32, ipc: js_sys::Uint8Array) {
            let Some(path) = self.ahead.borrow_mut().out.remove(&id) else { return };
            if let Ok(table) = Table::from_ipc(&ipc.to_vec()) {
                self.files.ahead.lock().unwrap_or_else(|e| e.into_inner()).insert(path, table);
            }
        }

        /// A helper could not read table `id`: it is read when opened (and says why then).
        pub fn helper_failed(&self, id: u32) {
            self.ahead.borrow_mut().out.remove(&id);
        }

        /// Answers a `kitchen.runtime.v1.Request` with an `Answer` (an error is an `Answer` too).
        pub fn answer(&self, request: Vec<u8>) -> js_sys::Promise {
            let names: Vec<String> =
                self.files.picked.lock().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect();
            let runtime = Answers { service: &self.service, files: &names };
            let bytes = kitchen_web::worker::answer(&runtime, &request);
            js_sys::Promise::resolve(&JsValue::from(js_sys::Uint8Array::from(bytes.as_slice())))
        }
    }

    /// The service as a [`kitchen_client::Runtime`], for kitchen-web's worker side.
    struct Answers<'a> {
        service: &'a Service,
        files: &'a [String],
    }

    impl kitchen_client::Runtime for Answers<'_> {
        fn call(
            &self,
            _caller: &kitchen_client::Caller,
            request: kitchen_client::Request,
        ) -> kitchen_client::Reply<kitchen_client::Answer> {
            crate::answers::answer(self.service, self.files, request)
        }
    }

    #[wasm_bindgen]
    extern "C" {
        #[wasm_bindgen(js_namespace = console, js_name = error)]
        fn console_error(s: &str);
    }
}
