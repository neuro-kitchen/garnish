//! garnish's helper: one runs in each of kitchen-web's helper workers (`helper-worker.js`) of a
//! page that runs alone. The engine hands it a table the user picked and has not opened yet
//! (`helper_next` in garnish-engine-web); it reads it (CSV, TSV, Parquet, Arrow IPC, JSON: the
//! engine's own reading, [`garnish_io::from_bytes`]) and answers it as Arrow IPC, which the engine
//! keeps, so opening it is instant.
#![cfg(target_family = "wasm")]

use js_sys::{Reflect, Uint8Array};
use wasm_bindgen::prelude::*;

/// Runs the module's static constructors once, right after loading (`helper-worker.js` calls it).
#[unsafe(no_mangle)]
pub extern "C" fn _initialize() {
    unsafe extern "C" {
        fn __wasm_call_ctors();
    }
    // SAFETY: called once, before anything else in the module runs
    unsafe { __wasm_call_ctors() }
}

/// One unit: `{id, path, file}` in, the table as Arrow IPC out.
#[wasm_bindgen]
pub fn help(unit: JsValue) -> Result<Uint8Array, JsValue> {
    let path = Reflect::get(&unit, &"path".into())?.as_string().ok_or_else(|| JsValue::from_str("path is missing"))?;
    let file: web_sys::File = Reflect::get(&unit, &"file".into())?.dyn_into()?;
    let buffer = web_sys::FileReaderSync::new()?.read_as_array_buffer(&file)?;
    let bytes = Uint8Array::new(&buffer).to_vec();
    let table = garnish_io::from_bytes(&path, &bytes).map_err(|e| JsValue::from_str(&format!("{path}: {e}")))?;
    let ipc = table.to_ipc().map_err(|e| JsValue::from_str(&format!("{path}: {e}")))?;
    Ok(Uint8Array::from(ipc.as_slice()))
}
