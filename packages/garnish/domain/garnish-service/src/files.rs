//! Where tables come from and go to: the disk ([`Disk`], a computer or a server), or the files a
//! page picked (garnish-engine-web's). Raw is only read; a save makes a new file.

use garnish_core::Table;

/// The files a [`Service`](crate::Service) reads and writes, by the path the caller gave
/// (relative to the runtime's folder, or a name in the folder a page picked).
pub trait Files: Send + Sync {
    /// The table at `path`, as read (a large file mapped, on a computer).
    fn read(&self, path: &str) -> Result<Table, String>;
    /// The raw file's state (size, date), to tell when it changed; null when unknown.
    fn state(&self, path: &str) -> serde_json::Value {
        let _ = path;
        serde_json::Value::Null
    }
    /// Writes `table` at `path` for a run to read (inside the runtime's own folder).
    fn write(&self, table: &Table, path: &str) -> Result<(), String>;
    /// Saves `table` as a new file at `path`: never over `raw`, never over a file that is there.
    fn save(&self, table: &Table, path: &str, raw: Option<&str>) -> Result<(), String>;
}

#[cfg(not(target_family = "wasm"))]
pub use disk::Disk;

#[cfg(not(target_family = "wasm"))]
mod disk {
    use std::path::{Path, PathBuf};

    use garnish_core::Table;
    use garnish_core::kitchen_table::mapped::{Cache, SourceState};

    /// The files of a folder on this computer: large tables mapped into `.garnish/variables`.
    pub struct Disk {
        folder: PathBuf,
        cache: Cache,
    }

    impl Disk {
        /// The files of `folder`.
        pub fn new(folder: &Path) -> Self {
            Self { folder: folder.to_path_buf(), cache: garnish_io::variables(folder) }
        }

        /// `path` inside the folder (an absolute path under it is kept; anything outside is refused).
        fn at(&self, path: &str) -> Result<PathBuf, String> {
            let p = Path::new(path);
            // A caller of the app's own process may name any file it opened (a file dialog)
            if p.is_absolute() && !p.starts_with(&self.folder) {
                return Ok(p.to_path_buf());
            }
            kitchen_client::inside(&self.folder, p).map_err(|e| e.to_string())
        }
    }

    impl super::Files for Disk {
        fn read(&self, path: &str) -> Result<Table, String> {
            let p = self.at(path)?;
            garnish_io::open_table(&p, &self.cache, &Default::default()).map_err(|e| format!("{path}: {e}"))
        }

        fn state(&self, path: &str) -> serde_json::Value {
            self.at(path).ok().and_then(|p| SourceState::of(&p)).map(|s| serde_json::to_value(s).unwrap_or_default()).unwrap_or_default()
        }

        fn write(&self, table: &Table, path: &str) -> Result<(), String> {
            let p = self.folder.join(path);
            if let Some(dir) = p.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            garnish_io::write_table(table, &p).map_err(|e| format!("{}: {e}", p.display()))
        }

        fn save(&self, table: &Table, path: &str, raw: Option<&str>) -> Result<(), String> {
            let p = self.at(path)?;
            if let Some(raw) = raw {
                garnish_io::protect_raw(&self.at(raw)?, &p).map_err(|e| e.to_string())?;
            }
            garnish_io::save_new_table(table, &p).map_err(|e| e.to_string())
        }
    }
}
