//! Raw is never touched: steps work on copies in memory, and a derived table is saved as a new file.

use std::path::{Path, PathBuf};

use garnish_core::Table;

use crate::{IoError, IoResult, write_table};

/// `path` with its links and `..` resolved, as far as it exists.
fn resolved(path: &Path) -> PathBuf {
    if let Ok(p) = path.canonicalize() {
        return p;
    }
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    match (parent.canonicalize(), path.file_name()) {
        (Ok(p), Some(name)) => p.join(name),
        _ => path.to_path_buf(),
    }
}

fn refused(path: &Path, message: &str) -> IoError {
    IoError::Invalid { path: path.display().to_string(), message: message.into() }
}

/// An error when writing `output` would touch `raw`: the file itself (through a link too), its
/// columns' sidecar, or anything inside it (a Zarr folder).
pub fn protect_raw(raw: &Path, output: &Path) -> IoResult<()> {
    let (r, o) = (resolved(raw), resolved(output));
    if o.starts_with(&r) || o == resolved(&crate::columns_path(raw)) {
        return Err(refused(output, "this is the raw table, which is never changed: choose another name"));
    }
    Ok(())
}

/// Saves a derived table as a new file: `path` must not exist.
pub fn save_new_table(table: &Table, path: &Path) -> IoResult<()> {
    for p in [path.to_path_buf(), crate::columns_path(path)] {
        // A dangling link counts as there
        if p.symlink_metadata().is_ok() {
            return Err(refused(&p, "this file is already there: a derived table is saved as a new file"));
        }
    }
    write_table(table, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use garnish_core::ColumnData;

    #[test]
    fn raw_is_never_written() {
        let dir = std::env::temp_dir().join(format!("garnish-io-protect-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("in.zarr")).unwrap();
        let raw = dir.join("raw.csv");
        std::fs::write(&raw, "x\n1\n").unwrap();
        for bad in ["raw.csv", "in.zarr/../raw.csv", "raw.csv.columns.json"] {
            assert!(protect_raw(&raw, &dir.join(bad)).is_err(), "{bad}");
        }
        assert!(protect_raw(&dir.join("in.zarr"), &dir.join("in.zarr/x.csv")).is_err());
        protect_raw(&raw, &dir.join("new.csv")).unwrap();
        let t = Table::from_columns(vec![("x", ColumnData::F64(vec![2.0]))]).unwrap();
        assert!(save_new_table(&t, &raw).is_err());
        save_new_table(&t, &dir.join("new.csv")).unwrap();
        assert!(save_new_table(&t, &dir.join("new.csv")).is_err());
        assert_eq!(std::fs::read_to_string(&raw).unwrap(), "x\n1\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
