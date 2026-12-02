//! Opening a table, and the active table as a file the runtime reads.

use std::path::{Path, PathBuf};

use garnish_core::Table;

use crate::{AppViewModel, ExampleKind, LoadedTable};

/// Reading a table file.
pub struct OpenJob {
    pub path: PathBuf,
}

impl OpenJob {
    /// The table (blocking).
    pub fn run(self) -> Result<LoadedTable, String> {
        let name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string());
        let table = garnish_io::read_table(&self.path).map_err(|e| format!("{name}: {e}"))?;
        Ok(LoadedTable::from_table(name, Some(self.path), false, table))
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

/// A Parquet result's table (written to a scratch file: the reader takes paths).
pub(crate) fn parquet_table(bytes: &[u8]) -> Result<Table, String> {
    let dir = std::env::temp_dir().join(format!("garnish-result-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{:016x}.parquet", fxhash(bytes)));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    let t = garnish_io::read_table(&path).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&path);
    t
}

fn fxhash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

impl AppViewModel {
    /// The job that opens `path` (the view runs it, then [`Self::take_open`]).
    pub fn open_job(&mut self, path: PathBuf) -> OpenJob {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.status = format!("Opening {name}…");
        OpenJob { path }
    }

    /// Takes an opened table (or why it did not open).
    pub fn take_open(&mut self, opened: Result<LoadedTable, String>) {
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

    /// The active table as a file the runtime reads: its own file, or (an example, a table
    /// curated in Explore) a Parquet copy in `.garnish/tables/`.
    pub(crate) fn table_file(&self) -> Result<PathBuf, String> {
        let loaded = self.active_table.as_ref().ok_or("no table open")?;
        if let Some(p) = &loaded.path
            && !loaded.is_example
            && !self.has_active_curation()
        {
            return Ok(p.clone());
        }
        let dir = self.workspace.join(".garnish").join("tables");
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let safe: String = loaded.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let path = if self.has_active_curation() {
            dir.join(format!("{safe}_curated_{}.parquet", loaded.id))
        } else {
            dir.join(format!("{safe}.parquet"))
        };
        self.protect_raw(&path)?;
        garnish_io::write_table(&loaded.table, &path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }

    /// The table before Explore's steps, as a file: its own, or a Parquet copy of an example.
    pub(crate) fn raw_table_file(&self) -> Result<PathBuf, String> {
        let raw = self.raw_table.as_ref().ok_or("no table open")?;
        if let Some(p) = &raw.path {
            return Ok(p.clone());
        }
        let dir = self.workspace.join(".garnish").join("tables");
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(format!("raw_{}.parquet", raw.id));
        garnish_io::write_table(&raw.table, &path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }

    /// Loads one of the bundled datasets (in memory; no job: it is made, not read).
    pub fn open_example(&mut self, kind: ExampleKind) {
        self.load_example(kind);
    }
}
