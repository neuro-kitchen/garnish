//! `garnish-app`: desktop binary assembling `garnish-runtime` (`kitchen-client::Local`),
//! `garnish-app-viewmodels`, `garnish-app-views` (GPUI on `kitchen-shell`) and the plugins this
//! build has (`garnish-app-api`).

extern crate gpui_kit as gpui;

use std::path::PathBuf;
use std::sync::Arc;

use garnish_app_viewmodels::AppViewModel;
use gpui::component::TitleBar;
use gpui::{
    Bounds, TaskExt as _, TitlebarOptions, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowOptions,
    px, size,
};
use kitchen_ui::icons::AppAssets;
use kitchen_ui::theme::{self, Look, Palette};

/// The plugins this build has (none yet: a domain plugin goes in `apps/desktop/plugins/<domain>`
/// and is pushed here).
fn register_plugins() {
    let plugins: Vec<Arc<dyn garnish_app_api::plugin::Plugin>> = Vec::new();
    garnish_app_api::register(plugins);
}

fn main() -> anyhow::Result<()> {
    garnish_core::init();
    register_plugins();
    let arg_path = std::env::args().nth(1).filter(|a| !a.starts_with('-')).map(PathBuf::from);
    let (workspace, initial_file) = match arg_path {
        Some(p) if p.is_file() || p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zarr")) => {
            let ws = p.parent().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
            (ws, Some(p))
        }
        Some(dir) => (dir, None),
        None => (std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")), None),
    };
    let light = std::env::args().any(|a| a == "--light");
    let probed = garnish_app_viewmodels::device::probe_compute(None);
    let runtime = Arc::new(
        garnish_runtime::local(&workspace, probed.active, 2)
            .map_err(|e| anyhow::anyhow!("failed to open garnish runtime: {e}"))?,
    );
    let factory: garnish_app_viewmodels::RuntimeFactory = Arc::new(|ws, target| {
        garnish_runtime::local(ws, target, 2)
            .map(|r| Arc::new(r) as Arc<dyn kitchen_client::Runtime>)
            .map_err(|e| e.to_string())
    });
    let mut vm = AppViewModel::new(runtime, workspace, probed.label).with_runtime_factory(factory);
    if let Some(path) = initial_file {
        vm.open_path(path);
    }

    gpui_kit::application().with_assets(AppAssets::new().all_icons()).run(move |cx| {
        gpui_kit::init(cx);
        theme::fonts::load(cx);
        theme::use_look(Look::new(Palette::PAPRIKA).with_dark(!light), cx);
        garnish_app_views::bind_keys(cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some("garnish".into()), ..TitleBar::title_bar_options() }),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1280.0), px(800.0)), cx))),
            window_min_size: Some(size(px(480.0), px(360.0))),
            app_id: Some("org.neuro-kitchen.garnish".into()),
            window_background: WindowBackgroundAppearance::Transparent,
            window_decorations: Some(WindowDecorations::Client),
            ..TitleBar::window_options()
        };
        garnish_app_views::open_shell(vm, options, cx).detach_and_log_err(cx);
        cx.activate(true);
    });
    Ok(())
}
