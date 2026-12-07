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
    /// Writes `table` at `path` for a run to read (inside the runtime's own folder): where it went,
    /// as a run names it.
    fn write(&self, table: &Table, path: &str) -> Result<String, String>;
    /// `path` as a run reads it (a full path where there is a disk).
    fn locate(&self, path: &str) -> Result<String, String> {
        Ok(path.to_string())
    }
    /// Writes a figure (`svg`) at `path`, as SVG, PDF or PNG by its extension; never over raw. A
    /// page has no disk: it downloads the SVG instead.
    fn write_figure(&self, svg: &str, path: &str, raw: Option<&str>) -> Result<String, String> {
        let _ = (svg, path, raw);
        Err("figures are written by the desktop app or a server; a page downloads them".into())
    }
    /// Saves `table` as a new file at `path`: never over `raw`, never over a file that is there.
    fn save(&self, table: &Table, path: &str, raw: Option<&str>) -> Result<(), String>;
}

#[cfg(not(target_family = "wasm"))]
pub use disk::Disk;

#[cfg(not(target_family = "wasm"))]
mod disk {
    use std::path::{Path, PathBuf};

    use garnish_core::Table;
    use garnish_core::kitchen_dataframe::mapped::{Cache, SourceState};

    /// The files of a folder on this computer: large tables mapped into `.garnish/variables`.
    pub struct Disk {
        folder: PathBuf,
        cache: Cache,
        /// Full paths outside the folder are taken.
        anywhere: bool,
    }

    impl Disk {
        /// The files of `folder`, nothing outside it: a server's.
        pub fn new(folder: &Path) -> Self {
            // As the runtime names it, so a path under it is seen to be
            let folder = folder.canonicalize().unwrap_or_else(|_| folder.to_path_buf());
            Self { cache: garnish_io::variables(&folder), folder, anywhere: false }
        }

        /// The files of `folder`, and any other by its full path: the desktop app's, whose user
        /// chooses files in a dialog.
        pub fn anywhere(folder: &Path) -> Self {
            Self { anywhere: true, ..Self::new(folder) }
        }

        /// `path` in the folder (an absolute path under it is kept); outside it only when allowed.
        fn at(&self, path: &str) -> Result<PathBuf, String> {
            let p = Path::new(path);
            if self.anywhere && p.is_absolute() {
                return Ok(p.to_path_buf());
            }
            kitchen_client::for_clients(&self.folder, "garnish", p).map_err(|e| e.to_string())
        }

        /// `path`, for a file to write. On a server, a file that is there is never written over.
        fn to_write(&self, path: &str) -> Result<PathBuf, String> {
            let p = self.at(path)?;
            if !self.anywhere && p.exists() {
                return Err(format!("{path} is there: choose another name"));
            }
            Ok(p)
        }

        /// `path`, for a table made for a run: garnish's own copies may be made again.
        fn scratch(&self, path: &str) -> Result<PathBuf, String> {
            let p = self.at(path)?;
            let own = p.starts_with(self.folder.join(".garnish").join("tables"));
            if own { Ok(p) } else { self.to_write(path) }
        }
    }

    impl super::Files for Disk {
        fn read(&self, path: &str) -> Result<Table, String> {
            let p = self.at(path)?;
            garnish_io::open_table(&p, &self.cache, &Default::default()).map_err(|e| format!("{path}: {e}"))
        }

        fn state(&self, path: &str) -> serde_json::Value {
            self.at(path)
                .ok()
                .and_then(|p| SourceState::of(&p))
                .map(|s| serde_json::to_value(s).unwrap_or_default())
                .unwrap_or_default()
        }

        fn write(&self, table: &Table, path: &str) -> Result<String, String> {
            let p = self.scratch(path)?;
            if let Some(dir) = p.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            garnish_io::write_table(table, &p).map_err(|e| format!("{}: {e}", p.display()))?;
            Ok(p.display().to_string())
        }

        fn locate(&self, path: &str) -> Result<String, String> {
            self.at(path).map(|p| p.display().to_string())
        }

        fn write_figure(&self, svg: &str, path: &str, raw: Option<&str>) -> Result<String, String> {
            let p = self.to_write(path)?;
            if let Some(raw) = raw {
                garnish_io::protect_raw(&self.at(raw)?, &p).map_err(|e| e.to_string())?;
            }
            garnish_plot::export::write(svg, &p).map_err(|e| e.to_string())?;
            Ok(p.display().to_string())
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
