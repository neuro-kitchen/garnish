//! Shared GPUI [`Workbench`] entity and [`WorkbenchEvent`]s observed by every screen.

use garnish_viewmodels::{AppViewModel, StatOp};
use gpui::{App, AppContext as _, Entity};

/// The window's state: the view-model every screen draws, as one GPUI entity. A change is an
/// update of it (`cx.notify()`): every screen observes it and redraws, and the frame hears its
/// events (a table opened: the welcome page closes). No screen reaches another.
pub struct Workbench {
    pub vm: AppViewModel,
    /// Work in progress off the UI thread (a table being read, a run).
    pub busy: bool,
}

/// What the frame does on the workbench's behalf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkbenchEvent {
    /// A table opened (a file, a recent one, an example): the welcome page closes, Data shows it.
    TableOpened,
    /// Show the welcome page again (Help → Welcome, Data's empty state).
    ShowWelcome,
    /// Close the welcome page.
    DismissWelcome,
    /// Open the frame's file picker.
    OpenPicker,
    /// Show the Explore workspace.
    ShowData,
    /// Show the Statistics workspace.
    ShowStatistics,
    /// Show the Figures workspace.
    ShowFigures,
    /// Show the Code workspace.
    ShowCode,
    /// Close the palette creator.
    ClosePalette,
    /// Open the floating Palette Creator modal.
    OpenPaletteCreator,
}

impl gpui::EventEmitter<WorkbenchEvent> for Workbench {}

/// The handle every screen holds.
pub type SharedVm = Entity<Workbench>;

impl Workbench {
    /// Opens the table at `path` off the UI thread; Data shows it when it is read.
    pub fn open(wb: &SharedVm, path: std::path::PathBuf, cx: &mut App) {
        let job = wb.update(cx, |w, cx| {
            w.busy = true;
            cx.notify();
            w.vm.open_job(path)
        });
        let task = cx.background_spawn(async move { job.run() });
        let wb = wb.clone();
        cx.spawn(async move |cx| {
            let opened = task.await;
            let _ = wb.update(cx, |w, cx| {
                let ok = opened.is_ok();
                w.vm.take_open(opened);
                w.busy = false;
                if ok {
                    cx.emit(WorkbenchEvent::TableOpened);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs `ops` on the active table through the runtime, off the UI thread (`pipeline`: the
    /// Pipeline's steps, which get their headlines).
    pub fn run(wb: &SharedVm, ops: Vec<StatOp>, pipeline: bool, cx: &mut App) {
        let job = wb.update(cx, |w, cx| {
            let job = if pipeline { w.vm.pipeline_job() } else { w.vm.run_job(ops) };
            match job {
                Ok(j) => {
                    w.busy = true;
                    cx.notify();
                    Some(j)
                }
                Err(e) => {
                    w.vm.error = Some(e.clone());
                    w.vm.status = e;
                    cx.notify();
                    None
                }
            }
        });
        let Some(job) = job else { return };
        let task = cx.background_spawn(async move { job.run() });
        let wb = wb.clone();
        cx.spawn(async move |cx| {
            let outcome = task.await;
            let _ = wb.update(cx, |w, cx| {
                w.vm.take_runs(outcome, pipeline);
                w.busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Draws every Statistics view whose output is stale, each off the UI thread.
    pub fn refresh_views(wb: &SharedVm, cx: &mut App) {
        let dark = kitchen_ui::theme::is_dark();
        let jobs = wb.update(cx, |w, _| w.vm.stale_view_jobs(dark));
        for job in jobs {
            let task = cx.background_spawn(async move { job.run() });
            let wb = wb.clone();
            cx.spawn(async move |cx| {
                let (id, stamp, out) = task.await;
                let _ = wb.update(cx, |w, cx| {
                    w.vm.take_view_output(id, stamp, out);
                    cx.notify();
                });
            })
            .detach();
        }
    }

    /// Runs view `id`'s test through the runtime, off the UI thread; the result stays on the view.
    pub fn run_view_test(wb: &SharedVm, id: usize, cx: &mut App) {
        let job = wb.update(cx, |w, cx| {
            let job = w.vm.view_test_job(id);
            match &job {
                Ok(_) => w.busy = true,
                Err(e) => {
                    w.vm.error = Some(e.clone());
                    w.vm.status = e.clone();
                }
            }
            cx.notify();
            job.ok()
        });
        let Some(job) = job else { return };
        let task = cx.background_spawn(async move { job.run() });
        let wb = wb.clone();
        cx.spawn(async move |cx| {
            let (id, result, record) = task.await;
            let _ = wb.update(cx, |w, cx| {
                w.vm.take_view_test(id, result, record);
                w.busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs analysis `id` through the runtime, off the UI thread.
    pub fn run_analysis(wb: &SharedVm, id: usize, cx: &mut App) {
        let job = wb.update(cx, |w, cx| {
            let job = w.vm.analysis_job(id);
            match &job {
                Ok(_) => w.busy = true,
                Err(e) => {
                    w.vm.error = Some(e.clone());
                    w.vm.status = e.clone();
                }
            }
            cx.notify();
            job.ok()
        });
        let Some(job) = job else { return };
        let task = cx.background_spawn(async move { job.run() });
        let wb = wb.clone();
        cx.spawn(async move |cx| {
            let (id, result, record) = task.await;
            let _ = wb.update(cx, |w, cx| {
                w.vm.take_analysis(id, result, record);
                w.busy = false;
                cx.notify();
            });
        })
        .detach();
    }

    /// Switches the compute backend from Settings → Compute.
    pub fn switch_runtime(wb: &SharedVm, preferred: Option<String>, cx: &mut App) {
        wb.update(cx, |w, cx| {
            w.vm.switch_compute_runtime(preferred);
            cx.notify();
        });
    }
}

/// File → Export figure as SVG…: where, chosen in a save dialog (the workspace by default).
pub(crate) fn export_svg(wb: &SharedVm, cx: &mut App) {
    let dir = wb.read(cx).vm.workspace.clone();
    let rx = cx.prompt_for_new_path(&dir, Some("figure.svg"));
    let wb = wb.clone();
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(path))) = rx.await {
            let _ = wb.update(cx, |w, cx| {
                if let Err(e) = w.vm.export_active_svg(&path) {
                    w.vm.error = Some(e);
                }
                cx.notify();
            });
        }
    })
    .detach();
}
