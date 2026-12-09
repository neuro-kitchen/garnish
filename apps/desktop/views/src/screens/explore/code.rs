//! Code on the table: kitchen-editor's Console on a table (Python, Rust or SQL steps) on the table
//! Explore shows; a step's answer opens as a table (a new file in `.garnish/cache/table-code/`,
//! the source never written), and Convert to script opens the steps in the Code view. It runs on
//! the Code view's Console session (one per project). garnish gives the rows, their columns (for
//! kitchen's examples, each ending with a plot: a view of that plot) and where scripts are
//! written (`.garnish/ops/`). On a computer only (the steps run programs).

use std::rc::Rc;

use garnish_app_viewmodels::jobs::{ShownRows, keep_code_answer};
use gpui::{App, AppContext as _, Context, Entity, Window};
use kitchen_editor::{ConsoleEvent, ConsoleView, Rows, Session, TableHost};

use super::ExploreWorkspace;
use crate::{SharedVm, Workbench};

/// The table Explore shows, and the Code view's folder.
struct Host {
    wb: SharedVm,
}

impl TableHost for Host {
    fn rows(&self, cx: &mut App) -> Option<Rows> {
        let rows: ShownRows = self.wb.read(cx).vm.shown_rows()?;
        Some(rows)
    }

    fn script_path(&self, name: &str, cx: &App) -> std::path::PathBuf {
        // The Code view's folder, so the script opens there
        self.wb.read(cx).vm.ops_dir().join(name)
    }

    fn columns(&self, cx: &App) -> Vec<(String, bool)> {
        let vm = &self.wb.read(cx).vm;
        vm.active_table
            .as_ref()
            .map(|t| t.columns.iter().map(|c| (c.name.clone(), c.is_numeric)).collect())
            .unwrap_or_default()
    }
}

/// The pane: the Console on Explore's table, on the Code view's `session`.
pub(super) fn table_code(
    wb: &SharedVm,
    session: Session,
    window: &mut Window,
    cx: &mut Context<ExploreWorkspace>,
) -> Entity<ConsoleView> {
    let host = Rc::new(Host { wb: wb.clone() });
    // Its examples are written for the table shown (kitchen's), each ending with a plot
    let pane = cx.new(|cx| ConsoleView::for_table(host, session, "garnish's Explore", window, cx));
    cx.subscribe(&pane, |this, _, e: &ConsoleEvent, cx| match e {
        // The answer as a new file, written off the UI thread, then opened like any table
        ConsoleEvent::Answer { step, table } => {
            let (table, path) = (table.clone(), this.wb.read(cx).vm.code_answer_path(*step));
            let wb = this.wb.clone();
            let write = cx.background_executor().spawn({
                let path = path.clone();
                async move { keep_code_answer(&table, &path) }
            });
            cx.spawn(async move |_, cx| {
                let written = write.await;
                let _ = cx.update(|cx| match written {
                    Ok(()) => Workbench::open(&wb, path, cx),
                    Err(e) => wb.update(cx, |w, cx| {
                        w.vm.status = format!("The step's answer was not kept: {e}");
                        cx.notify();
                    }),
                });
            })
            .detach();
        }
        ConsoleEvent::Status(s) => this.wb.update(cx, |w, cx| {
            w.vm.status = s.clone();
            cx.notify();
        }),
        // The steps as a script: the Code workspace opens it
        ConsoleEvent::Convert { path } => this.wb.update(cx, |w, cx| {
            w.open_script = Some(path.clone());
            cx.emit(crate::app::workbench::WorkbenchEvent::ShowCode);
        }),
        // An example's plot of its answer: a view of that plot, on the columns it names
        ConsoleEvent::Plot { kind, mapping } => {
            // kitchen's kind as garnish's (both named alike), when garnish has it
            let kind: Option<garnish_app_viewmodels::session::PlotKind> =
                serde_json::to_value(kind).ok().and_then(|v| serde_json::from_value(v).ok());
            let Some(kind) = kind else { return };
            this.wb.update(cx, |w, cx| {
                w.vm.add_stat_view(kind);
                let id = w.vm.selected_view_id;
                if let Some(v) = w.vm.session.views.iter_mut().find(|v| v.id == id) {
                    v.x = mapping.x.clone().or(v.x.take());
                    v.y = mapping.y.clone().or(v.y.take());
                    if mapping.group.is_some() {
                        v.groups = mapping.group.clone();
                        v.color_by = mapping.group.clone();
                    }
                    if !mapping.columns.is_empty() {
                        v.columns = mapping.columns.clone();
                    }
                }
                cx.notify();
            });
        }
        ConsoleEvent::Show { .. } | ConsoleEvent::Made | ConsoleEvent::Reset => {}
    })
    .detach();
    pane
}
