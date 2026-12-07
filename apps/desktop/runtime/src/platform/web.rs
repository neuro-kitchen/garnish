//! A browser tab (WebAssembly). Two builds: with threads (shared memory: served cross-origin
//! isolated, as `garnish serve --web` does) and without.

/// Runs `work` on a web worker called `name` (threaded build only).
pub fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    #[cfg(target_feature = "atomics")]
    return wasm_thread::Builder::new().name(name.into()).spawn(work).map(|_| ());
    #[cfg(not(target_feature = "atomics"))]
    {
        let _ = (name, work);
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "this build of the page has no web workers"))
    }
}

/// Where tables come from, for the title bar: the server that sent the page, or "This browser"
/// for a page that runs alone.
pub fn host_label() -> String {
    if !super::remote::served() {
        return "This browser".into();
    }
    web_sys::window()
        .and_then(|w| w.location().host().ok())
        .filter(|h| !h.is_empty())
        .unwrap_or_else(|| "This browser".into())
}

const SESSION_KEY: &str = "garnish-session";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok()?
}

/// Keeps `json` (the session as it is now) in the browser's storage for the next visit.
pub fn keep_session(json: &str) -> Result<(), String> {
    storage()
        .ok_or("no browser storage")?
        .set_item(SESSION_KEY, json)
        .map_err(|e| format!("the browser did not keep it: {e:?}"))
}

/// The session the last visit kept, if any.
pub fn kept_session() -> Option<String> {
    storage()?.get_item(SESSION_KEY).ok()?
}
