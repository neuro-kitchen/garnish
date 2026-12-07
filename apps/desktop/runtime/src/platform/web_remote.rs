//! A page's link to its runtime, through kitchen's runtime API (kitchen-web): the server that
//! served it (`garnish serve`: WebTransport, Connect where UDP is blocked), or, for a page alone
//! (GitHub Pages), its engine worker on the files the user picked. Both answer the same calls
//! (`table.open`, `table.range`, `table.close`, `app.call`). The link is a
//! [`kitchen_client::Runtime`]: the app's jobs call it from web workers (the threaded build); the
//! page's main thread never waits on it.

use std::sync::{Arc, OnceLock};

use kitchen_client::{Answer, Caller, Request};
pub use kitchen_web::page::Transport;

static LINK: OnceLock<Arc<kitchen_web::page::PageLink>> = OnceLock::new();

fn caller() -> Caller {
    Caller::new("page", "garnish page")
}

/// Keeps the page's link once it signed in (or its engine started).
pub fn set_link(link: Arc<kitchen_web::page::PageLink>) {
    let _ = LINK.set(link);
}

/// The page's link, as the runtime the app calls.
pub fn runtime() -> Option<Arc<dyn kitchen_client::Runtime>> {
    LINK.get().map(|l| l.clone() as Arc<dyn kitchen_client::Runtime>)
}

/// Whether a server sent the page (the start page found `garnish serve` behind it).
pub fn served() -> bool {
    LINK.get().is_some_and(|l| l.transport() != Transport::Worker)
}

/// Whether the page runs alone: its tables are the files the user picks.
pub fn runs_alone() -> bool {
    LINK.get().is_some_and(|l| l.transport() == Transport::Worker)
}

/// Table extensions accepted by the browser's file picker (`kitchenFiles.pickFiles`).
const TABLE_ACCEPT: &str = ".csv,.tsv,.txt,.parquet,.arrow,.ipc,.feather,.json,.ndjson,.jsonl";

/// kitchen-web's shared page file picker (`window.kitchenFiles`, from `files.js`).
fn kitchen_files() -> Option<wasm_bindgen::JsValue> {
    let window = web_sys::window()?;
    js_sys::Reflect::get(&window, &"kitchenFiles".into()).ok().filter(|f| f.is_object())
}

/// Calls a method on `window.kitchenFiles` that returns a promise of `[{path, file}]` or null.
async fn picked(name: &str, arg: wasm_bindgen::JsValue) -> Result<Option<js_sys::Array>, String> {
    let files = kitchen_files().ok_or("this page has no kitchenFiles (kitchen-web's files.js)")?;
    let pick: js_sys::Function = js_sys::Reflect::get(&files, &name.into())
        .ok()
        .and_then(|f| wasm_bindgen::JsCast::dyn_into(f).ok())
        .ok_or_else(|| format!("kitchenFiles has no {name}"))?;
    let promise: js_sys::Promise =
        wasm_bindgen::JsCast::dyn_into(pick.call1(&files, &arg).map_err(|e| format!("{e:?}"))?)
            .map_err(|_| "the picker gave no promise".to_string())?;
    let out = wasm_bindgen_futures::JsFuture::from(promise).await.map_err(|e| format!("{e:?}"))?;
    Ok((!out.is_null() && !out.is_undefined()).then(|| js_sys::Array::from(&out)))
}

/// Asks the user for tables (`folder`: a folder, with the browser's folder chooser where there
/// is one) and hands them to the page's engine; the tables among them, by path. None when the
/// dialog was closed.
pub async fn pick_files(folder: bool) -> Result<Vec<String>, String> {
    let chosen = if folder {
        picked("pickFolder", wasm_bindgen::JsValue::UNDEFINED).await?
    } else {
        picked("pickFiles", TABLE_ACCEPT.into()).await?
    };
    match chosen {
        Some(files) => take_files(files).await,
        None => Ok(Vec::new()),
    }
}

/// Hands `files` (`[{path, file}]`) to the page's engine; the tables among them.
pub async fn take_files(files: js_sys::Array) -> Result<Vec<String>, String> {
    let link = LINK.get().ok_or("the page has no engine")?;
    let n = files.length();
    link.set_files(files.into()).map_err(|e| e.to_string())?;
    let tables = match link.call_async(&caller(), Request::Sources).await.map_err(|e| e.to_string())? {
        Answer::Sources { sources } => sources.into_iter().map(|s| s.path).collect::<Vec<_>>(),
        other => return Err(format!("unexpected answer to sources: {other:?}")),
    };
    if tables.is_empty() {
        return Err(format!(
            "No table among the {n} file(s): garnish reads CSV, TSV, Parquet, Arrow IPC, JSON and NDJSON"
        ));
    }
    Ok(tables)
}

/// What is dropped on the page (`[{path, file}]`): kitchen-web's `files.js` calls
/// `kitchenFiles.onDrop`, set here.
pub fn drops() -> futures_channel::mpsc::UnboundedReceiver<js_sys::Array> {
    let (tx, rx) = futures_channel::mpsc::unbounded();
    let handler = wasm_bindgen::closure::Closure::<dyn FnMut(wasm_bindgen::JsValue)>::new(
        move |entries: wasm_bindgen::JsValue| {
            let _ = tx.unbounded_send(js_sys::Array::from(&entries));
        },
    );
    if let Some(files) = kitchen_files() {
        let _ = js_sys::Reflect::set(&files, &"onDrop".into(), handler.as_ref());
    }
    // The page's for its whole life
    handler.forget();
    rx
}

/// Saves `bytes` as a download called `name` (a figure, a saved table).
pub fn download(name: &str, bytes: &[u8], mime: &str) -> Result<(), String> {
    use wasm_bindgen::JsCast as _;
    let fail = |e: wasm_bindgen::JsValue| format!("{e:?}");
    let parts = js_sys::Array::of1(&js_sys::Uint8Array::from(bytes).into());
    let options = web_sys::BlobPropertyBag::new();
    options.set_type(mime);
    let blob = web_sys::Blob::new_with_u8_array_sequence_and_options(&parts, &options).map_err(fail)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(fail)?;
    let document = web_sys::window().and_then(|w| w.document()).ok_or("no document")?;
    let a: web_sys::HtmlAnchorElement =
        document.create_element("a").map_err(fail)?.dyn_into().map_err(|_| "not a link")?;
    a.set_href(&url);
    a.set_download(name);
    a.click();
    let _ = web_sys::Url::revoke_object_url(&url);
    Ok(())
}
