//! What a domain plugin adds to garnish's view-models. The core works on any table; a plugin
//! brings its domain (its panel is drawn through `garnish_app_api::PanelPlugin`). Its pipeline ops
//! are the runtime's (`garnish-pipeline`), so a headless run has them too.
//!
//! Plugins are compiled in (Rust has no stable plugin ABI): the binary registers the ones it is
//! built with ([`register`]) before the app starts. Programs under another licence stay separate
//! processes the app runs (`tools/`); they are never linked.

use std::sync::{Arc, OnceLock};

pub trait AppPlugin: Send + Sync + 'static {
    /// Its key in logs and, later, in the session document.
    fn id(&self) -> &'static str;
    fn name(&self) -> &'static str;
}

static PLUGINS: OnceLock<Vec<Arc<dyn AppPlugin>>> = OnceLock::new();

/// Registers the plugins the app is built with (once, before it starts).
pub fn register(plugins: Vec<Arc<dyn AppPlugin>>) {
    if PLUGINS.set(plugins).is_err() {
        tracing::warn!("plugins are registered once");
    }
}

/// The registered plugins (none when [`register`] was not called: tests, a core-only build).
pub fn plugins() -> &'static [Arc<dyn AppPlugin>] {
    PLUGINS.get().map_or(&[], Vec::as_slice)
}
