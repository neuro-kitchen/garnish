//! Calls to the runtime that the UI thread asks for and never waits on: a browser page's main
//! thread may not wait (its runtime is a server, or a worker), and the desktop's should not. A
//! command that needs the runtime queues a [`CallJob`] ([`AppViewModel::call`]); the views run
//! each off the UI thread ([`AppViewModel::take_calls`], `Workbench::drain`) and hand the answer
//! back ([`AppViewModel::finish_call`]), which does what [`Then`] says.
//!
//! The longer work (opening a table, a view drawn, a test run) has jobs of its own (`jobs/`,
//! `views.rs`); they call the runtime the same way, off the UI thread.

use std::path::PathBuf;
use std::sync::Arc;

use garnish_operations::guide::DataCheckItem;
use garnish_plot::ThemeName;
use garnish_plot::scene::Scene;
use kitchen_client::{Answer, Caller, Reply, Request, Runtime, TableInfo};
use kitchen_contract::OpSpec;
use serde_json::{Value, json};

use crate::{AppViewModel, ExampleKind, LoadedTable, SavedFigure};

/// What a table opened becomes.
#[derive(Debug, Clone)]
pub enum Opened {
    /// The table read from its file (or an example): raw, Explore's steps start again.
    Raw { path: Option<PathBuf>, example: Option<ExampleKind> },
    /// The raw table after Explore's steps (`generation`: dropped when the steps changed again).
    Curated { generation: u64 },
    /// A table code handed over in the Console.
    Made { path: PathBuf },
}

/// What to do with an answer.
#[derive(Debug, Clone)]
pub enum Then {
    /// `ops`: the operations the runtime offers.
    Ops,
    /// `table.open`: `opened` (what the runtime was asked to open) becomes `what`.
    Open { opened: String, what: Opened },
    /// `garnish.table.role`: the active table's columns again.
    Role,
    /// `garnish.column.samples`: values to start a filter on `column` with.
    Samples { column: String },
    /// `garnish.figure.scene` of the quick plot (`stamp`: dropped when it changed again).
    QuickScene { stamp: u64 },
    /// `garnish.figure.scene` of saved figure `figure`, redrawn in `theme`.
    Redrawn { figure: usize, theme: ThemeName, drawing: garnish_plot::Drawing },
    /// `garnish.view.figure`: a figure for Figures made from view `view`.
    ViewFigure { view: usize, title: String, subtitle: String, doc: crate::session::ViewDoc },
    /// `garnish.checks` for the chosen measure and groups (`stamp` as for the quick plot).
    Checks { stamp: u64 },
    /// A file written (a table saved, a figure exported): what to say.
    Saved { what: String },
    /// `garnish.figure.svg`, for a page to download as `name`.
    Download { name: String },
}

/// One call, run anywhere (blocking).
pub struct CallJob {
    runtime: Arc<dyn Runtime>,
    caller: Caller,
    request: Request,
    pub then: Then,
}

impl CallJob {
    /// Makes the call and waits for its answer (off the UI thread).
    pub fn run(self) -> (Then, Reply<Answer>) {
        let answer = self.runtime.call(&self.caller, self.request);
        (self.then, answer)
    }
}

/// One of garnish's own calls (`app.call`), waited for: what jobs off the UI thread use.
pub(crate) fn app_call(runtime: &dyn Runtime, caller: &Caller, method: &str, body: Value) -> Result<Value, String> {
    match runtime.call(caller, Request::AppCall { method: method.into(), body }).map_err(|e| e.to_string())? {
        Answer::AppAnswer { body } => Ok(body),
        other => Err(format!("unexpected answer to {method}: {other:?}")),
    }
}

/// Opens `path` with `steps` in the runtime, waited for.
pub(crate) fn open_table(
    runtime: &dyn Runtime,
    caller: &Caller,
    path: &str,
    steps: Value,
) -> Result<TableInfo, String> {
    match runtime.call(caller, Request::TableOpen { path: path.into(), steps }).map_err(|e| e.to_string())? {
        Answer::Table { info } => Ok(info),
        other => Err(format!("unexpected answer to table.open: {other:?}")),
    }
}

fn body(answer: Reply<Answer>) -> Result<Value, String> {
    match answer.map_err(|e| e.to_string())? {
        Answer::AppAnswer { body } => Ok(body),
        other => Err(format!("unexpected answer: {other:?}")),
    }
}

impl AppViewModel {
    /// Queues `request`; its answer does `then`.
    pub(crate) fn call(&mut self, request: Request, then: Then) {
        self.calls.push(CallJob { runtime: self.runtime.clone(), caller: self.caller.clone(), request, then });
    }

    /// Queues one of garnish's calls (`garnish.*`).
    pub(crate) fn call_app(&mut self, method: &str, body: Value, then: Then) {
        self.call(Request::AppCall { method: method.into(), body }, then);
    }

    /// The calls queued since last asked: the views run each off the UI thread.
    pub fn take_calls(&mut self) -> Vec<CallJob> {
        std::mem::take(&mut self.calls)
    }

    /// Whether calls are queued.
    pub fn has_calls(&self) -> bool {
        !self.calls.is_empty()
    }

    /// Takes a call's answer.
    pub fn finish_call(&mut self, then: Then, answer: Reply<Answer>) {
        match then {
            Then::Ops => match answer {
                Ok(Answer::Ops { ops }) => self.ops = ops,
                Ok(other) => self.error = Some(format!("unexpected answer to ops: {other:?}")),
                Err(e) => self.error = Some(format!("The operations could not be listed: {e}")),
            },
            Then::Open { opened, what } => match answer {
                Ok(Answer::Table { info }) => self.opened(&opened, &info, what),
                Ok(other) => self.error = Some(format!("unexpected answer to table.open: {other:?}")),
                Err(e) => {
                    self.status = "Could not open the table".into();
                    self.error = Some(format!("{opened}: {e}"));
                }
            },
            Then::Role => {
                match body(answer).and_then(|b| serde_json::from_value::<TableInfo>(b).map_err(|e| e.to_string())) {
                    Ok(info) => {
                        for t in self.active_table.iter_mut().chain(self.raw_table.iter_mut()) {
                            t.refresh_columns(&info);
                        }
                    }
                    Err(e) => self.error = Some(format!("The role was not changed: {e}")),
                }
            }
            Then::Samples { column } => {
                match body(answer).and_then(|b| serde_json::from_value::<Vec<String>>(b).map_err(|e| e.to_string())) {
                    Ok(values) => {
                        self.samples.insert(column, values);
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            Then::QuickScene { stamp } => {
                if stamp != self.quick_stamp {
                    return;
                }
                match body(answer)
                    .and_then(|b| serde_json::from_value::<Scene>(b["scene"].clone()).map_err(|e| e.to_string()))
                {
                    Ok(scene) => self.take_quick_scene(scene),
                    Err(e) => self.error = Some(format!("The plot was not drawn: {e}")),
                }
            }
            Then::Redrawn { figure, theme, drawing } => {
                match body(answer)
                    .and_then(|b| serde_json::from_value::<Scene>(b["scene"].clone()).map_err(|e| e.to_string()))
                {
                    Ok(scene) => {
                        if let Some(f) = self.figures.iter_mut().find(|f| f.id == figure) {
                            f.drawing = drawing;
                            f.theme = theme;
                            f.scene = scene;
                        }
                    }
                    Err(e) => self.error = Some(format!("Figure {figure}: {e}")),
                }
            }
            Then::ViewFigure { view, title, subtitle, doc } => {
                match body(answer)
                    .and_then(|b| serde_json::from_value::<garnish_service::MadeFigure>(b).map_err(|e| e.to_string()))
                {
                    Ok(made) => {
                        let id = self.next_figure_id_bump();
                        self.figures.push(SavedFigure {
                            id,
                            title,
                            subtitle,
                            theme: self.active_theme,
                            drawing: made.drawing,
                            table: made.table,
                            scene: made.scene,
                            view_id: Some(view),
                            view: Some(doc),
                        });
                        if !self.pinned_figures.contains(&id) {
                            self.pinned_figures.push(id);
                        }
                        self.status = format!("Figure {id} made");
                    }
                    Err(e) => self.error = Some(format!("The figure was not made: {e}")),
                }
            }
            Then::Checks { stamp } => {
                if stamp != self.quick_stamp {
                    return;
                }
                match body(answer)
                    .and_then(|b| serde_json::from_value::<Vec<DataCheckItem>>(b).map_err(|e| e.to_string()))
                {
                    Ok(checks) => self.data_checks = checks,
                    Err(e) => self.error = Some(format!("The checks failed: {e}")),
                }
            }
            Then::Saved { what } => match body(answer) {
                Ok(b) => {
                    let at = b["path"].as_str().unwrap_or_default();
                    self.status = format!("{what} {at}");
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            },
            Then::Download { name } => match body(answer) {
                Ok(b) => {
                    let svg = b["svg"].as_str().unwrap_or_default();
                    match garnish_app_runtime::platform::remote::download(&name, svg.as_bytes(), "image/svg+xml") {
                        Ok(()) => self.status = format!("Downloaded {name}"),
                        Err(e) => self.error = Some(e),
                    }
                }
                Err(e) => self.error = Some(e),
            },
        }
    }

    /// Takes a table the runtime opened.
    fn opened(&mut self, opened: &str, info: &TableInfo, what: Opened) {
        match what {
            Opened::Raw { path, example } => {
                let loaded = LoadedTable::from_info(info, opened, path.clone(), example.is_some());
                if let Some(p) = path
                    && !self.opened_paths.contains(&p)
                {
                    self.opened_paths.insert(0, p);
                }
                self.status = format!("Opened {}", loaded.name);
                self.error = None;
                self.opening = None;
                self.set_loaded_table(loaded, example);
            }
            Opened::Curated { generation } => {
                if generation != self.curation_generation {
                    return;
                }
                let Some(raw) = self.raw_table.clone() else { return };
                let curated = LoadedTable::from_info(info, opened, raw.path.clone(), raw.is_example);
                self.curation_reports = curated.reports.clone();
                self.derived_columns = curated.derived.clone();
                let active = self.curation_steps.iter().filter(|s| s.enabled).count();
                self.status = if active == 0 {
                    format!("{} ({} rows · raw source)", curated.name, curated.rows())
                } else {
                    format!(
                        "{}: {} → {} rows ({active} active step{})",
                        curated.name,
                        raw.rows(),
                        curated.rows(),
                        if active == 1 { "" } else { "s" }
                    )
                };
                let ex = self.active_example;
                self.apply_active_table(curated, ex);
            }
            Opened::Made { path } => {
                let loaded = LoadedTable::from_info(info, opened, Some(path), false);
                self.console_made.retain(|t| t.name != loaded.name);
                self.console_made.push(loaded);
                self.save_variables();
            }
        }
    }

    /// Queues opening `opened` (a path, or `example:<name>`) with no steps.
    pub(crate) fn call_open(&mut self, opened: String, what: Opened) {
        self.call(Request::TableOpen { path: opened.clone(), steps: Value::Null }, Then::Open { opened, what });
    }

    /// Queues the values a filter on `column` of the active table starts with (once per table).
    pub fn ask_samples(&mut self, column: &str) {
        let Some(t) = &self.active_table else { return };
        if self.samples.contains_key(column) {
            return;
        }
        // Asked once: an empty list until the answer
        self.samples.insert(column.to_string(), Vec::new());
        let body = json!({ "table": t.handle, "column": column });
        self.call_app("garnish.column.samples", body, Then::Samples { column: column.to_string() });
    }

    /// Values to start a filter on `column` with (empty until the runtime answered).
    pub fn samples(&self, column: &str) -> &[String] {
        self.samples.get(column).map(Vec::as_slice).unwrap_or(&[])
    }

    /// The runtime the screens ask (for rows on screen: `table.range`, off the UI thread).
    pub fn runtime(&self) -> Arc<dyn Runtime> {
        self.runtime.clone()
    }

    /// Whether the app has files of its own (the desktop) or downloads them (a page).
    pub fn local_files(&self) -> bool {
        garnish_app_runtime::platform::LOCAL_FILES
    }

    /// Who the screens call the runtime as.
    pub fn caller(&self) -> Caller {
        self.caller.clone()
    }

    /// The operations the runtime offers (`ops`), as last answered.
    pub fn ops(&self) -> &[OpSpec] {
        &self.ops
    }
}

/// Rows of an open table, as a screen shows them.
pub struct RowsPage {
    /// The rows the view has (sorted and filtered).
    pub total: usize,
    /// The rows asked for (fewer at the view's end), without their numbers.
    pub table: garnish_core::Table,
    /// Each row's number in the table.
    pub rows: Vec<usize>,
}

/// `len` rows of open table `handle` from `start` (blocking: call it off the UI thread), sorted by
/// `sort` (column, descending) and only those whose column reads `only`'s value.
pub fn table_rows(
    runtime: &dyn Runtime,
    caller: &Caller,
    handle: &str,
    sort: Option<(String, bool)>,
    only: Option<(String, String)>,
    start: usize,
    len: usize,
) -> Result<RowsPage, String> {
    use garnish_service::{OnlyValue, ROW, RowView, SortBy};
    let view = RowView {
        sort: sort.map(|(column, descending)| SortBy { column, descending }),
        only: only.map(|(column, value)| OnlyValue { column, value }),
    };
    let request = Request::TableRange {
        table: handle.into(),
        columns: Vec::new(),
        start: start as u64,
        len: len as u64,
        view: serde_json::to_value(&view).unwrap_or_default(),
        compression: "lz4".into(),
    };
    let rows = match runtime.call(caller, request).map_err(|e| e.to_string())? {
        Answer::Rows { rows } => rows,
        other => return Err(format!("unexpected answer to table.range: {other:?}")),
    };
    let table = garnish_core::Table::from_ipc(&rows.ipc).map_err(|e| e.to_string())?;
    let numbers: Vec<usize> =
        table.values(ROW).map(|v| v.into_iter().map(|r| r.unwrap_or(0.0) as usize).collect()).unwrap_or_default();
    let names: Vec<String> = table.names().into_iter().filter(|n| n != ROW).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let table = table.select(&refs).map_err(|e| e.to_string())?;
    Ok(RowsPage { total: rows.total as usize, table, rows: numbers })
}
