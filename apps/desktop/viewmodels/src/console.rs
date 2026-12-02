//! What the Console works on: the open tables by name, their columns written as Arrow files under
//! `.garnish/variables` when code first uses them. Code maps those files, never the raw one.
//!
//! - A folder per table as it is (its file, that file's size and date, Explore's steps), so the next
//!   run of the app uses the same files; the least recently used go when the folder is over its limit.
//! - `.garnish/workspace.json`: the list, as saved data.
//! - `.garnish/made`: the tables code handed over, there again when the app starts.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use garnish_core::Table;
use garnish_core::kitchen_table::mapped::{self, Cache, SourceState};
use kitchen_scripts::{ColumnFile, Sent, Variable, Variables};
use serde::Serialize;

use crate::{AppViewModel, LoadedTable};

struct Entry {
    variable: Variable,
    id: u64,
    table: Table,
    /// Its columns' folder.
    folder: PathBuf,
    /// The folder a large file's columns are mapped from (no steps done).
    opened: Option<PathBuf>,
    source: Option<PathBuf>,
    state: Option<SourceState>,
}

/// The tables the Console can name.
pub struct ConsoleTables {
    workspace: PathBuf,
    cache: Cache,
    tables: Vec<Entry>,
}

/// One column is written at a time, so two cells do not write the same file.
static WRITING: Mutex<()> = Mutex::new(());

/// The list as saved (`.garnish/workspace.json`).
#[derive(Serialize)]
struct Saved {
    version: u32,
    variables: Vec<SavedVariable>,
}

#[derive(Serialize)]
struct SavedVariable {
    name: String,
    title: String,
    rows: usize,
    source: Option<PathBuf>,
    source_state: Option<SourceState>,
    columns: Vec<SavedColumn>,
}

#[derive(Serialize)]
struct SavedColumn {
    name: String,
    kind: &'static str,
    /// Its Arrow file, once code used it.
    file: Option<mapped::ColumnFile>,
}

impl Entry {
    /// The column mapped by the app, when code can read it as it is: one file for both.
    fn shared(&self, at: usize) -> Option<mapped::ColumnFile> {
        let path = column_path(self.opened.as_ref()?, at);
        path.is_file().then(|| mapped::ColumnFile::of(&path).ok()).flatten()
    }
}

fn column_path(folder: &Path, at: usize) -> PathBuf {
    folder.join(format!("{at}.arrow"))
}

impl Variables for ConsoleTables {
    fn list(&self) -> Vec<Variable> {
        self.tables.iter().map(|t| t.variable.clone()).collect()
    }

    fn column(&self, variable: &str, column: &str) -> Result<ColumnFile, String> {
        let t = self.tables.iter().find(|t| t.variable.name == variable).ok_or_else(|| format!("no table {variable}"))?;
        let at = t.table.names().iter().position(|c| c == column).ok_or_else(|| format!("{variable} has no column {column}"))?;
        if let Some(f) = t.shared(at) {
            return Ok(ColumnFile { file: f.file, values: f.values, offsets: f.offsets });
        }
        // A large Parquet file's column gets its file when first used: the one for both
        if t.opened.is_some() && t.table.in_batches() {
            t.table.column(column).map_err(|e| e.to_string())?;
            if let Some(f) = t.shared(at) {
                return Ok(ColumnFile { file: f.file, values: f.values, offsets: f.offsets });
            }
        }
        let _one = WRITING.lock().unwrap_or_else(|e| e.into_inner());
        std::fs::create_dir_all(&t.folder).map_err(|e| format!("{}: {e}", t.folder.display()))?;
        let path = column_path(&t.folder, at);
        let new = !path.is_file();
        let f = t.table.column_file(column, &path).map_err(|e| e.to_string())?;
        if new {
            self.cache.touch(&t.folder);
            // The open tables' stay
            self.cache.prune(&self.tables.iter().flat_map(|t| std::iter::once(t.folder.clone()).chain(t.opened.clone())).collect::<Vec<_>>());
            self.save();
        }
        Ok(ColumnFile { file: f.file, values: f.values, offsets: f.offsets })
    }
}

impl ConsoleTables {
    /// Saves the list to `.garnish/workspace.json`, when it changed.
    fn save(&self) {
        let variables = self
            .tables
            .iter()
            .map(|t| SavedVariable {
                name: t.variable.name.clone(),
                title: t.variable.title.clone(),
                rows: t.variable.rows,
                source: t.source.clone(),
                source_state: t.state,
                columns: t
                    .variable
                    .columns
                    .iter()
                    .enumerate()
                    .map(|(i, (name, number))| {
                        let path = column_path(&t.folder, i);
                        // Only where a file is: nothing is written for the list
                        let written = || path.is_file().then(|| t.table.column_file(name, &path).ok()).flatten();
                        let file = t.shared(i).or_else(written);
                        SavedColumn { name: name.clone(), kind: if *number { "number" } else { "text" }, file }
                    })
                    .collect(),
            })
            .collect();
        let dir = self.workspace.join(".garnish");
        let path = dir.join("workspace.json");
        let Ok(text) = serde_json::to_string_pretty(&Saved { version: 1, variables }) else { return };
        if std::fs::read_to_string(&path).is_ok_and(|now| now == text) {
            return;
        }
        // Whole or not at all. Nothing depends on it: a failed write is tried again with the next change
        let part = dir.join(format!("workspace.json.part-{}", std::process::id()));
        if std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&part, text)).and_then(|_| std::fs::rename(&part, &path)).is_err() {
            let _ = std::fs::remove_file(&part);
        }
    }
}

fn hash(text: &str) -> u64 {
    text.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

impl AppViewModel {
    /// The tables code can name: the open one as it is now, the same before Explore's steps
    /// (`sepal_raw`) when there are steps, and those code handed over.
    pub fn console_tables(&self) -> ConsoleTables {
        // Tables of no file are this run of the app's own: ids start again with the next
        static RUN: std::sync::OnceLock<String> = std::sync::OnceLock::new();
        let run = RUN.get_or_init(|| {
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            format!("{}-{now}", std::process::id())
        });
        let steps: Vec<_> = self.curation_steps.iter().filter(|s| s.enabled).map(|s| &s.kind).collect();
        let steps = if steps.is_empty() { String::new() } else { serde_json::to_string(&steps).unwrap_or_default() };
        let mut all: Vec<(String, &LoadedTable, &str)> = Vec::new();
        if let Some(t) = &self.active_table {
            all.push((Variable::name_for(&t.name), t, &steps));
            if let Some(raw) = self.raw_table.as_ref().filter(|_| !steps.is_empty()) {
                all.push((format!("{}_raw", Variable::name_for(&raw.name)), raw, ""));
            }
        }
        all.extend(self.console_made.iter().map(|t| (Variable::name_for(&t.name), t, "")));
        let cache = garnish_io::variables(&self.workspace);
        let mut tables: Vec<Entry> = Vec::new();
        for (base, t, steps) in all {
            let taken = |n: &str| tables.iter().any(|t| t.variable.name == n);
            let name = if taken(&base) { (2..).map(|i| format!("{base}_{i}")).find(|n| !taken(n)).unwrap_or(base) } else { base };
            let folder = match (&t.path, t.source) {
                (Some(path), Some(state)) => {
                    let mut folder = cache.folder_of(path, state).into_os_string();
                    folder.push(format!("-{:016x}", hash(&format!("{}{steps}", env!("CARGO_PKG_VERSION")))));
                    PathBuf::from(folder)
                }
                _ => cache.dir.join(format!("run-{run}-{}", t.id)),
            };
            let opened = match (&t.path, t.source) {
                (Some(path), Some(state)) if steps.is_empty() => Some(cache.folder_of(path, state)),
                _ => None,
            };
            let columns = t.columns.iter().map(|c| (c.name.clone(), c.is_numeric)).collect();
            let version = folder.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let variable = Variable { name, title: t.name.clone(), rows: t.table.height(), version, columns };
            tables.push(Entry { variable, id: t.id, table: t.table.clone(), folder, opened, source: t.path.clone(), state: t.source });
        }
        ConsoleTables { workspace: self.workspace.clone(), cache, tables }
    }

    /// Saves the variables list (the tables changed).
    pub fn save_variables(&self) {
        self.console_tables().save();
    }

    /// Where the Console keeps its files.
    pub fn console_dir(&self) -> PathBuf {
        self.workspace.join(".garnish").join("console")
    }

    /// Where the tables code handed over are kept.
    fn made_dir(&self) -> PathBuf {
        self.workspace.join(".garnish").join("made")
    }

    /// The tables code handed over in earlier runs of the app, and the list saved. Files left by
    /// tables of no file (a day old, so another window's stay) are removed.
    pub fn restore_variables(&mut self) {
        for d in std::fs::read_dir(garnish_io::variables_dir(&self.workspace)).into_iter().flatten().flatten() {
            let name = d.file_name().to_string_lossy().into_owned();
            let old = d.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|e| e.as_secs() > 86_400);
            if old && (name.starts_with("run-") || name.contains(".part-")) {
                let _ = std::fs::remove_dir_all(d.path());
            }
        }
        let mut files: Vec<PathBuf> = std::fs::read_dir(self.made_dir()).into_iter().flatten().flatten().map(|e| e.path()).collect();
        files.sort();
        for path in files {
            if garnish_io::TableFormat::of(&path).is_ok()
                && let Err(e) = self.add_made(&path)
            {
                self.error = Some(format!("{}: {e}", path.display()));
            }
        }
        self.save_variables();
    }

    fn add_made(&mut self, path: &Path) -> Result<(), String> {
        let state = SourceState::of(path);
        let table = garnish_io::open_table(path, &garnish_io::variables(&self.workspace), &Default::default()).map_err(|e| e.to_string())?;
        let name = path.file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let loaded = LoadedTable::from_table(name.clone(), Some(path.to_path_buf()), false, table).read_at(state);
        self.console_made.retain(|t| t.name != name);
        self.console_made.push(loaded);
        Ok(())
    }

    /// Takes the tables code handed over, kept in `.garnish/made` (the same name again replaces it).
    pub fn take_sent(&mut self, sent: Vec<Sent>) {
        let dir = self.made_dir();
        for s in sent {
            let name = Variable::name_for(&s.name);
            let ext = s.file.extension().unwrap_or_default().to_string_lossy().into_owned();
            let path = dir.join(format!("{name}.{ext}"));
            // Renamed into place: a table mapped from the one before keeps its data
            let kept = std::fs::create_dir_all(&dir).and_then(|_| std::fs::rename(&s.file, &path)).map_err(|e| e.to_string());
            match kept.and_then(|_| self.add_made(&path)) {
                Ok(()) => {
                    for other in ["csv", "arrow"].iter().filter(|o| **o != ext) {
                        let _ = std::fs::remove_file(dir.join(format!("{name}.{other}")));
                    }
                    self.status = format!("{name} is in the variables");
                }
                Err(e) => self.error = Some(format!("{name}: {e}")),
            }
            let _ = std::fs::remove_file(&s.file);
        }
        self.save_variables();
    }

    /// Opens a table code handed over.
    pub fn open_variable(&mut self, name: &str) {
        let tables = self.console_tables();
        let Some(id) = tables.tables.iter().find(|t| t.variable.name == name).map(|t| t.id) else { return };
        let Some(t) = self.console_made.iter().find(|t| t.id == id).cloned() else { return };
        // The one open now stays in the list
        if let Some(now) = self.raw_table.clone()
            && !self.console_made.iter().any(|t| t.id == now.id)
        {
            self.console_made.push(now);
        }
        self.console_made.retain(|x| x.id != id);
        self.status = format!("Opened {}", t.name);
        self.set_loaded_table(t, None);
    }
}
