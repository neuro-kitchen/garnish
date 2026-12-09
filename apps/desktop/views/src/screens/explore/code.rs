//! Code on the table: kitchen-editor's Console on a table (Python, Rust or SQL steps) on the table
//! Explore shows; a step's answer opens as a table (a new file in `.garnish/cache/table-code/`,
//! the source never written), and Convert to script opens the steps in the Code view. It runs on
//! the Code view's Console session (one per project). garnish gives the rows, its examples and
//! where scripts are written (`.garnish/ops/`). On a computer only (the steps run programs).

use std::rc::Rc;

use garnish_app_viewmodels::jobs::{ShownRows, keep_code_answer};
use gpui::{App, AppContext as _, Context, Entity, Window};
use kitchen_editor::{ConsoleEvent, ConsoleView, Rows, Session, TableHost, TableLanguage};

use super::ExploreWorkspace;
use crate::{SharedVm, Workbench};

/// garnish's examples, on its bundled datasets' columns (iris).
const EXAMPLES: [(TableLanguage, &str); 3] = [
    (
        TableLanguage::Python,
        "# `df` is the table shown (Polars, else pandas). Leave the result in `df` (or `result`).\ndf = df.filter(pl.col(\"species\") != \"setosa\") if \"pl\" in dir() else df\n",
    ),
    (
        TableLanguage::Rust,
        "// `df` is the table shown: df.number(\"col\")?, df.text(\"col\")?, df.filter(|row| …), df.with(name, values).\nlet keep: Vec<bool> = df.text(\"species\")?.iter().map(|s| s != \"setosa\").collect();\ndf = df.filter(|row| keep[row]);\n",
    ),
    (
        TableLanguage::Sql,
        "-- The table shown is `t`; the query's answer opens as a table.\nSELECT species, count(*) AS n, avg(petal_length) AS mean_petal_length\nFROM t\nGROUP BY species\nORDER BY n DESC\n",
    ),
];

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
}

/// The pane: the Console on Explore's table, on the Code view's `session`.
pub(super) fn table_code(
    wb: &SharedVm,
    session: Session,
    window: &mut Window,
    cx: &mut Context<ExploreWorkspace>,
) -> Entity<ConsoleView> {
    let host = Rc::new(Host { wb: wb.clone() });
    let pane = cx.new(|cx| {
        EXAMPLES.into_iter().fold(
            ConsoleView::for_table(host, session, "garnish's Explore", window, cx),
            |t, (language, text)| t.example(language, text, window, cx),
        )
    });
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
        ConsoleEvent::Show { .. } | ConsoleEvent::Made | ConsoleEvent::Plot { .. } | ConsoleEvent::Reset => {}
    })
    .detach();
    pane
}
