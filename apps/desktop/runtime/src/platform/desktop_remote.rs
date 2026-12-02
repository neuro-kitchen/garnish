//! The desktop has no page link: its runtime is garnish's, in this process.

use std::sync::Arc;

/// None on the desktop.
pub fn runtime() -> Option<Arc<dyn kitchen_client::Runtime>> {
    None
}

/// The desktop was not served by a server.
pub fn served() -> bool {
    false
}

/// The desktop reads its own disk.
pub fn runs_alone() -> bool {
    false
}

/// The desktop opens files with its dialog.
pub async fn pick_files(_folder: bool) -> Result<Vec<String>, String> {
    Err("the desktop opens files with its dialog".into())
}

/// The desktop saves files where the user chose.
pub fn download(_name: &str, _bytes: &[u8], _mime: &str) -> Result<(), String> {
    Err("the desktop saves files where the user chose".into())
}
