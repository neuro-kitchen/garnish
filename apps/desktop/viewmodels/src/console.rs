//! What the console runs on: the active table and its workspace.

use std::path::PathBuf;

use garnish_core::Table;

/// The console cell's input: the table to hand it.
pub struct ConsoleInput {
    pub(crate) dir: PathBuf,
    pub(crate) table: Table,
    pub(crate) name: String,
}

impl ConsoleInput {
    /// Writes the table as Parquet (blocking): the cell's folder and its input
    /// (`{"table": path, "name": …, "columns": […]}`).
    pub fn prepare(self) -> Result<(PathBuf, serde_json::Value), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let path = self.dir.join("table.parquet");
        garnish_io::write_table(&self.table, &path).map_err(|e| format!("{}: {e}", path.display()))?;
        let cols = self.table.names();
        Ok((self.dir, serde_json::json!({"table": path.display().to_string(), "name": self.name, "columns": cols})))
    }
}
