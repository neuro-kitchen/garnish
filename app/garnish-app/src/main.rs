//! `garnish-app`: desktop binary assembling `garnish-runtime` (`kitchen-client::Local`),
//! `garnish-viewmodels`, and `garnish-views` (GPUI).

extern crate gpui_kit as gpui;

use std::path::PathBuf;
use std::sync::Arc;

use garnish_core::compute::ComputeTarget;
use garnish_viewmodels::AppViewModel;
use garnish_views::GarnishWindow;
use gpui::{AppContext, Application, WindowOptions};

fn main() -> anyhow::Result<()> {
    garnish_core::init();
    let workspace = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let target = ComputeTarget::from_env().unwrap_or(ComputeTarget::Cpu);
    let runtime = Arc::new(
        garnish_runtime::local(&workspace, target, 2)
            .map_err(|e| anyhow::anyhow!("failed to open garnish runtime: {e}"))?,
    );
    let vm = AppViewModel::new(runtime, workspace);

    Application::new().run(move |cx| {
        let mut vm_opt = Some(vm);
        let _ = cx.open_window(WindowOptions::default(), move |_window, cx| {
            let vm = vm_opt.take().expect("window opened once");
            cx.new(|_| GarnishWindow::new(vm))
        });
    });
    Ok(())
}
