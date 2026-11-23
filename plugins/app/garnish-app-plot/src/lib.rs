//! plot in the garnish app: the domain crate's formats and operations, and its panel. The
//! app core never names this crate; the app binary registers it ([`Plugin`]).

use gpui_kit::{AnyElement, App, IntoElement as _, ParentElement as _, SharedString, Styled as _, Window, div};
use garnish_app_core::plugin::AppPlugin;
use garnish_io::Formats;
use garnish_pipeline::run::Registry;
use garnish_session::Document;

pub struct Plugin;

impl AppPlugin for Plugin {
    fn id(&self) -> &'static str {
        "plot"
    }

    fn name(&self) -> &'static str {
        "plot"
    }

    fn register_formats(&self, formats: &mut Formats) {
        garnish_plot::register_formats(formats);
    }

    fn register_ops(&self, registry: &mut Registry) {
        garnish_plot::register_ops(registry);
    }

    fn panel(&self, document: &Document, _window: &mut Window, _cx: &mut App) -> Option<(&'static str, AnyElement)> {
        // What this plugin keeps in the session: `views[i].plugins.plot`
        let views = document.views.iter().filter(|v| v.plugins.contains_key(self.id())).count();
        let text = SharedString::from(format!("{views} of {} views carry plot data", document.views.len()));
        Some(("plot", div().text_xs().child(text).into_any_element()))
    }
}
