//! The plugin traits and their registration (once, by the app build, before it starts).

use std::sync::{Arc, OnceLock};

pub use garnish_app_viewmodels::plugin::AppPlugin;
use garnish_session::SessionDoc;
use gpui_kit::{AnyElement, App, Window};

/// A domain plugin's panel in the workbench, for the open session: its title and body.
pub trait PanelPlugin: Send + Sync + 'static {
    fn panel(&self, session: &SessionDoc, window: &mut Window, cx: &mut App) -> Option<(&'static str, AnyElement)>;
}

static PANELS: OnceLock<Vec<Arc<dyn PanelPlugin>>> = OnceLock::new();

/// A plugin that is both (as most are).
pub trait Plugin: AppPlugin + PanelPlugin {}
impl<T: AppPlugin + PanelPlugin> Plugin for T {}

/// Registers the plugins the app is built with, on both sides (once, before it starts).
pub fn register(plugins: Vec<Arc<dyn Plugin>>) {
    let apps: Vec<Arc<dyn AppPlugin>> = plugins.iter().map(|p| p.clone() as Arc<dyn AppPlugin>).collect();
    let panels: Vec<Arc<dyn PanelPlugin>> = plugins.into_iter().map(|p| p as Arc<dyn PanelPlugin>).collect();
    garnish_app_viewmodels::plugin::register(apps);
    let _ = PANELS.set(panels);
}

/// The registered panels (none when [`register`] was not called: tests, a core-only build).
pub fn panels() -> &'static [Arc<dyn PanelPlugin>] {
    PANELS.get().map_or(&[], Vec::as_slice)
}
