//! `garnish-app`: desktop binary assembling `garnish-runtime` (`kitchen-client::Local`),
//! `garnish-viewmodels`, and `garnish-views` (GPUI).

extern crate gpui_kit as gpui;

use std::path::PathBuf;
use std::sync::Arc;

use garnish_core::compute::ComputeTarget;
use garnish_viewmodels::AppViewModel;
use garnish_views::GarnishWindow;
use gpui::{AppContext, Bounds, TitlebarOptions, WindowBounds, WindowOptions, px, size};
use kitchen_ui::icons::AppAssets;
use kitchen_ui::theme::{self, Look, Palette};

fn main() -> anyhow::Result<()> {
    garnish_core::init();
    let workspace = std::env::args()
        .nth(1)
        .filter(|a| !a.starts_with('-'))
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let light = std::env::args().any(|a| a == "--light");
    let target = ComputeTarget::from_env().unwrap_or(ComputeTarget::Cpu);
    let runtime = Arc::new(
        garnish_runtime::local(&workspace, target, 2)
            .map_err(|e| anyhow::anyhow!("failed to open garnish runtime: {e}"))?,
    );
    let vm = AppViewModel::new(runtime, workspace);

    gpui_kit::application().with_assets(AppAssets::new()).run(move |cx| {
        gpui_kit::init(cx);
        theme::fonts::load(cx);
        theme::use_look(Look::new(Palette::TEAL).with_dark(!light), cx);
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let options = WindowOptions {
            titlebar: Some(TitlebarOptions { title: Some("garnish".into()), ..Default::default() }),
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size(px(1200.0), px(760.0)), cx))),
            window_min_size: Some(size(px(480.0), px(360.0))),
            ..Default::default()
        };
        let mut vm_opt = Some(vm);
        let _ = cx.open_window(options, move |_window, cx| {
            let vm = vm_opt.take().expect("window opened once");
            cx.new(|_| GarnishWindow::new(vm))
        });
        cx.activate(true);
    });
    Ok(())
}
