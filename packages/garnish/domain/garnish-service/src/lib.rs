//! garnish's work for a screen, the same wherever it runs: garnish's runtime in the desktop app,
//! `garnish serve` for a page, or a page's own worker (garnish-engine-web). A screen never holds
//! a table: it opens one here ([`Service::open`]: its rows and columns), asks for the rows it
//! shows ([`Service::rows`]) and for finished work ([`Service::call`]: a view drawn as a scene, its
//! checks and the tests that fit, a figure, a table written for a run or saved as a new file).
//!
//! | File | What |
//! |---|---|
//! | `files.rs` | where tables come from: the disk ([`Disk`]) or a page's picked files ([`Files`]) |
//! | `tables.rs` | open tables, their ids, rows by range in a screen's order ([`RowView`]) |
//! | `calls.rs` | the app's calls (`garnish.*`), JSON in and out |
//! | `examples.rs` | the example tables (`example:iris`) |
//!
//! Raw is never written: a table is read once and kept; steps make new tables in memory (mapped
//! when large); a save makes a new file.

mod calls;
pub mod examples;
mod files;
mod tables;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use garnish_core::Table;
use garnish_core::compute::ComputeTarget;
use kitchen_client::TableInfo;

pub use calls::{DrawRequest, Drawn, FigureRequest, METHODS, MadeFigure};
pub use examples::EXAMPLE;
#[cfg(not(target_family = "wasm"))]
pub use files::Disk;
pub use files::Files;
pub use tables::{Extra, OnlyValue, ROW, RowView, SortBy};

use tables::{Open, id_of, steps_of};

/// Tables kept open: the raw ones by path, the open ones by id.
#[derive(Default)]
struct State {
    raw: HashMap<String, Table>,
    open: HashMap<String, Open>,
}

/// garnish's work for screens over `files`.
pub struct Service {
    files: Arc<dyn Files>,
    target: ComputeTarget,
    state: Mutex<State>,
}

impl Service {
    /// The work over `files`, steps on `target`.
    pub fn new(files: Arc<dyn Files>, target: ComputeTarget) -> Self {
        Self { files, target, state: Mutex::new(State::default()) }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Opens the table at `path` (or an example, `example:iris`) with the curation `steps` (JSON;
    /// null for none). The same file and steps give the same id; the raw table is read once.
    pub fn open(&self, path: &str, steps: &serde_json::Value) -> Result<TableInfo, String> {
        let list = steps_of(steps)?;
        let id = id_of("t", path, &steps.to_string());
        if let Some(o) = self.state().open.get(&id) {
            return Ok(o.info.clone());
        }
        let raw = self.raw(path)?;
        let name = match path.strip_prefix(EXAMPLE) {
            Some(n) => n.to_string(),
            None => std::path::Path::new(path)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.into()),
        };
        let source = if path.starts_with(EXAMPLE) { serde_json::Value::Null } else { self.files.state(path) };
        let open = Open::curated(id.clone(), &name, path, &raw, &list, source);
        let info = open.info.clone();
        self.state().open.insert(id, open);
        Ok(info)
    }

    /// The raw table at `path`, read once.
    fn raw(&self, path: &str) -> Result<Table, String> {
        if let Some(t) = self.state().raw.get(path) {
            return Ok(t.clone());
        }
        let t = match path.strip_prefix(EXAMPLE) {
            Some(name) => examples::example(name).ok_or_else(|| format!("no example {name}"))?,
            None => self.files.read(path)?,
        };
        self.state().raw.insert(path.to_string(), t.clone());
        Ok(t)
    }

    /// Keeps `table` open as a table made from `from` by `what` (a view's steps): its id.
    pub(crate) fn keep(&self, from: &str, what: &str, name: &str, table: Table) -> TableInfo {
        let id = id_of("v", from, what);
        if let Some(o) = self.state().open.get(&id) {
            return o.info.clone();
        }
        let open = Open::new(id.clone(), name, table, Extra { path: from.into(), ..Default::default() });
        let info = open.info.clone();
        self.state().open.insert(id, open);
        info
    }

    /// `len` rows of open table `id` from `start`, of `columns` (all when empty), in `view`'s
    /// order: (rows in the view, Arrow IPC bytes, with each row's number in [`ROW`]).
    pub fn rows(
        &self,
        id: &str,
        columns: &[String],
        start: u64,
        len: u64,
        view: &serde_json::Value,
    ) -> Result<(u64, Vec<u8>), String> {
        let view: RowView = if view.is_null() {
            RowView::default()
        } else {
            serde_json::from_value(view.clone()).map_err(|e| format!("not a row view: {e}"))?
        };
        let mut state = self.state();
        let open = state.open.get_mut(id).ok_or_else(|| format!("no open table {id}"))?;
        open.rows(columns, start, len, &view)
    }

    /// Lets open table `id` go (its raw table stays, for the next steps).
    pub fn close(&self, id: &str) {
        self.state().open.remove(id);
    }

    /// Open table `id`, whole (for an op that runs here).
    pub fn table(&self, id: &str) -> Result<Table, String> {
        self.state().open.get(id).map(|o| o.table.clone()).ok_or_else(|| format!("no open table {id}"))
    }

    /// Open table `id`'s description.
    pub fn info(&self, id: &str) -> Result<TableInfo, String> {
        self.state().open.get(id).map(|o| o.info.clone()).ok_or_else(|| format!("no open table {id}"))
    }

    /// Changes column `column`'s role in raw table `path` and in every table open from it: their
    /// descriptions again (steps are run again from the changed raw table).
    pub(crate) fn set_role(&self, id: &str, column: &str, role: garnish_core::Role) -> Result<TableInfo, String> {
        let mut state = self.state();
        let open = state.open.get_mut(id).ok_or_else(|| format!("no open table {id}"))?;
        let mut meta = open.table.meta(column);
        meta.role = role;
        open.table.set_meta(column, meta.clone()).map_err(|e| e.to_string())?;
        let extra = Extra::of(&open.info);
        let name = open.info.name.clone();
        let table = open.table.clone();
        if let Some(raw) = state.raw.get_mut(&extra.path) {
            let _ = raw.set_meta(column, meta);
        }
        let again = Open::new(id.to_string(), &name, table, extra);
        let info = again.info.clone();
        state.open.insert(id.to_string(), again);
        Ok(info)
    }

    /// The compute target steps run on.
    pub fn target(&self) -> ComputeTarget {
        self.target
    }

    /// The files.
    pub fn files(&self) -> &Arc<dyn Files> {
        &self.files
    }
}
