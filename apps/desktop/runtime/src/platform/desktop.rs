//! The desktop (Linux, macOS, Windows).

/// Runs `work` on a new thread called `name`.
pub fn spawn(name: &str, work: impl FnOnce() + Send + 'static) -> std::io::Result<()> {
    std::thread::Builder::new().name(name.into()).spawn(work).map(|_| ())
}

/// Where tables come from, for the title bar.
pub fn host_label() -> String {
    "This computer".into()
}

/// The desktop keeps its session in the project (`.garnish/session.json`): nothing here.
pub fn keep_session(_json: &str) -> Result<(), String> {
    Ok(())
}

/// The desktop keeps its session in the project: none here.
pub fn kept_session() -> Option<String> {
    None
}
