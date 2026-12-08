//! Opening a table through the runtime, and an open table as a file a run reads.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use kitchen_client::{Caller, Runtime};
use serde_json::{Value, json};

use crate::calls::{app_call, open_table};
use crate::{AppViewModel, ExampleKind, LoadedTable};

/// Opening a table file: the runtime reads it (a large one mapped) and keeps it; the app gets its
/// handle.
pub struct OpenJob {
    pub path: PathBuf,
    /// This opening's ticket ([`AppViewModel::is_opening`]).
    pub ticket: u64,
    runtime: Arc<dyn Runtime>,
    caller: Caller,
}

impl OpenJob {
    /// The table's handle (blocking: the runtime reads it).
    pub fn run(self) -> Result<LoadedTable, String> {
        let opened = self.path.display().to_string();
        let info = open_table(self.runtime.as_ref(), &self.caller, &opened, Value::Null)?;
        Ok(LoadedTable::from_info(&info, &opened, Some(self.path), false))
    }
}

/// An open table as a run reads it: its own file when nothing was done to it, else a Parquet
/// copy the runtime writes in its folder (`.garnish/tables/`).
#[derive(Debug, Clone)]
pub(crate) struct TableRef {
    /// The runtime's table.
    pub handle: String,
    /// Its own file, unchanged (no example, no steps).
    pub file: Option<PathBuf>,
    /// The copy's name.
    pub name: String,
}

impl TableRef {
    /// The file a run reads (blocking: the runtime may write the copy).
    pub(crate) fn file(&self, runtime: &dyn Runtime, caller: &Caller) -> Result<PathBuf, String> {
        if let Some(p) = &self.file {
            if p.is_absolute() {
                return Ok(p.clone());
            }
            // A server's file, named in its folder
            let out = app_call(runtime, caller, "garnish.source.path", json!({ "path": p.display().to_string() }))?;
            return out["path"].as_str().map(PathBuf::from).ok_or_else(|| "the table was not found".to_string());
        }
        let body = json!({ "table": self.handle, "path": format!(".garnish/tables/{}.parquet", self.name) });
        let out = app_call(runtime, caller, "garnish.table.write", body)?;
        out["path"].as_str().map(PathBuf::from).ok_or_else(|| "the table was not written".to_string())
    }
}

/// The format name of a table file, by its extension.
pub(crate) fn table_format(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("csv") => "csv",
        Some("tsv") => "tsv",
        Some("arrow" | "ipc" | "feather") => "arrow-ipc",
        Some("json") => "json",
        Some("ndjson") => "ndjson",
        Some("zarr") => "zarr",
        _ => "parquet",
    }
}

impl AppViewModel {
    /// The job that opens `path` (the view runs it, then [`Self::take_open`]).
    pub fn open_job(&mut self, path: PathBuf) -> OpenJob {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.status = format!("Opening {name}…");
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let ticket = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        // Another table being opened is let go (its answer is dropped)
        self.opening = Some(ticket);
        OpenJob { path, ticket, runtime: self.runtime.clone(), caller: self.caller.clone() }
    }

    /// Whether a table is being opened.
    pub fn opening_any(&self) -> bool {
        self.opening.is_some()
    }

    /// Whether the opening of `ticket` still goes on.
    pub fn is_opening(&self, ticket: u64) -> bool {
        self.opening == Some(ticket)
    }

    /// Stops waiting for a table being opened.
    pub fn cancel_open(&mut self) {
        if self.opening.take().is_some() {
            self.status = "Stopped opening the table".into();
        }
    }

    /// Takes an opened table (or why it did not open); dropped when another opening replaced it.
    pub fn take_open(&mut self, ticket: u64, opened: Result<LoadedTable, String>) {
        if !self.is_opening(ticket) {
            return;
        }
        self.opening = None;
        match opened {
            Ok(loaded) => {
                if let Some(p) = &loaded.path
                    && !self.opened_paths.contains(p)
                {
                    self.opened_paths.insert(0, p.clone());
                }
                self.status = format!("Opened {}", loaded.name);
                self.error = None;
                self.set_loaded_table(loaded, None);
            }
            Err(e) => {
                self.status = "Could not open the table".into();
                self.error = Some(e);
            }
        }
    }

    /// The active table as a run reads it.
    pub(crate) fn table_ref(&self) -> Result<TableRef, String> {
        let loaded = self.active_table.as_ref().ok_or("no table open")?;
        let own = loaded.path.clone().filter(|_| !loaded.is_example && !self.has_active_curation());
        let safe: String = loaded.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let name = if self.has_active_curation() { format!("{safe}_curated_{}", loaded.id) } else { safe };
        Ok(TableRef { handle: loaded.handle.clone(), file: own, name })
    }

    /// The table before Explore's steps, as a run reads it.
    pub(crate) fn raw_table_ref(&self) -> Result<TableRef, String> {
        let raw = self.raw_table.as_ref().ok_or("no table open")?;
        Ok(TableRef {
            handle: raw.handle.clone(),
            file: raw.path.clone().filter(|_| !raw.is_example),
            name: format!("raw_{}", raw.id),
        })
    }

    /// Loads one of the bundled datasets (the runtime opens it by name).
    pub fn open_example(&mut self, kind: ExampleKind) {
        self.load_example(kind);
    }
}

/// Reads the table Explore shows, whole (blocking): what code on the table runs on.
#[cfg(not(target_family = "wasm"))]
pub type ShownRows = Box<dyn FnOnce() -> Result<garnish_core::Table, String> + Send>;

// On a computer only: the table-code view runs programs (garnish-io is native here)
#[cfg(not(target_family = "wasm"))]
impl AppViewModel {
    /// The table Explore shows (after its steps), to read off the UI thread: the rows
    /// kitchen-editor's table-code view runs a step on. None without a table.
    pub fn shown_rows(&self) -> Option<ShownRows> {
        let table = self.table_ref().ok()?;
        let (runtime, caller) = (self.runtime.clone(), self.caller.clone());
        let cache = garnish_io::variables(&self.workspace);
        Some(Box::new(move || {
            let file = table.file(runtime.as_ref(), &caller)?;
            garnish_io::open_table(&file, &cache, &Default::default()).map_err(|e| format!("{}: {e}", file.display()))
        }))
    }

    /// Where a step's answer is kept so it opens as a table: `.garnish/cache/table-code/`
    /// (remade by running the step again; the source is never written).
    pub fn code_answer_path(&self, step: usize) -> PathBuf {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        self.layout().cached("table-code").join(format!("step-{step}-{stamp}.parquet"))
    }
}

/// Writes a step's answer at `path` (blocking; off the UI thread).
#[cfg(not(target_family = "wasm"))]
pub fn keep_code_answer(table: &garnish_core::Table, path: &Path) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    garnish_io::write_table(table, path).map_err(|e| format!("{}: {e}", path.display()))
}
