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
    /// Show the Pipeline workspace.
    ShowPipeline,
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
        let mine = job.progress.clone();
        let task = cx.background_spawn(async move { job.run() });
        let weak = wb.downgrade();
        // How far a large table is, in the status line
        cx.spawn(async move |cx| {
            loop {
                cx.background_executor().timer(std::time::Duration::from_millis(300)).await;
                let going = weak.update(cx, |w, cx| {
                    let going = w.vm.is_opening(&mine);
                    if going && w.vm.show_opening() {
                        cx.notify();
                    }
                    going
                });
                if !going.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
        let wb = wb.clone();
        cx.spawn(async move |cx| {
            let opened = task.await;
            let _ = wb.update(cx, |w, cx| {
                let ok = opened.is_ok();
                w.vm.take_open(opened);
                w.busy = w.vm.opening_any();
                if ok {
                    cx.emit(WorkbenchEvent::TableOpened);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Looks every few seconds whether the raw file was changed outside the app, and says so.
    pub fn watch_raw(wb: &SharedVm, cx: &mut App) {
        let wb = wb.downgrade();
        cx.spawn(async move |cx| {
            let mut wait = std::time::Duration::from_secs(5);
            loop {
                cx.background_executor().timer(wait).await;
                let Ok(check) = wb.update(cx, |w, _| w.vm.raw_check()) else { return };
                let Some(check) = check else { continue };
                let job = check.clone();
                let (now, took) = cx
                    .background_spawn(async move {
                        let from = std::time::Instant::now();
                        (job.run(), from.elapsed())
                    })
                    .await;
                // A folder of very many files is looked at less often
                wait = (took * 20).max(std::time::Duration::from_secs(5));
                let alive = wb.update(cx, |w, cx| {
                    if w.vm.take_raw_check(check, now) {
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    return;
                }
            }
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

/// File → Save table as new file…: the table with its steps done; raw is never written.
pub(crate) fn save_table(wb: &SharedVm, cx: &mut App) {
    let vm = &wb.read(cx).vm;
    let Some(table) = &vm.active_table else { return };
    let at = table.path.clone().unwrap_or_else(|| vm.workspace.join("table.csv"));
    let dir = at.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let stem = at.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let rx = cx.prompt_for_new_path(&dir, Some(&format!("{stem}_derived.parquet")));
    let wb = wb.clone();
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(path))) = rx.await {
            let _ = wb.update(cx, |w, cx| {
                if let Err(e) = w.vm.save_table(&path) {
                    w.vm.error = Some(e);
                }
                cx.notify();
            });
        }
    })
    .detach();
}

/// File → Save session…: where, chosen in a save dialog (where it was last, by default).
pub(crate) fn save_session(wb: &SharedVm, cx: &mut App) {
    let vm = &wb.read(cx).vm;
    let at = vm.session_path.clone().unwrap_or_else(|| vm.workspace.join("session.json"));
    let dir = at.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    let name = at.file_name().map(|n| n.to_string_lossy().into_owned());
    let rx = cx.prompt_for_new_path(&dir, name.as_deref());
    let wb = wb.clone();
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(path))) = rx.await {
            let _ = wb.update(cx, |w, cx| {
                if let Err(e) = w.vm.save_session(&path) {
                    w.vm.error = Some(e);
                }
                cx.notify();
            });
        }
    })
    .detach();
}

/// File → Open session…: one chosen file, read and drawn off the UI thread.
pub(crate) fn open_session(wb: &SharedVm, cx: &mut App) {
    let rx = cx.prompt_for_paths(gpui::PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
    let wb = wb.clone();
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = rx.await else { return };
        let Some(path) = paths.into_iter().next() else { return };
        let job = wb.update(cx, |w, cx| {
            w.busy = true;
            cx.notify();
            w.vm.session_job(path)
        });
        let opened = cx.background_spawn(async move { job.run() }).await;
        let _ = wb.update(cx, |w, cx| {
            let ok = opened.is_ok();
            w.vm.take_session(opened);
            w.busy = false;
            if ok {
                cx.emit(WorkbenchEvent::TableOpened);
            }
            cx.notify();
        });
    })
    .detach();
}

/// File → Export figure…: where, chosen in a save dialog (the workspace by default).
pub(crate) fn export_figure(wb: &SharedVm, cx: &mut App) {
    let dir = wb.read(cx).vm.workspace.clone();
    let rx = cx.prompt_for_new_path(&dir, Some("figure.svg"));
    let wb = wb.clone();
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(path))) = rx.await {
            let _ = wb.update(cx, |w, cx| {
                if let Err(e) = w.vm.export_figure(&path) {
                    w.vm.error = Some(e);
                }
                cx.notify();
            });
        }
    })
    .detach();
}
