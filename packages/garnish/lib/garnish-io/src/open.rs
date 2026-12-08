//! Opening a table that may be larger than memory.

use std::path::{Path, PathBuf};

use garnish_core::Table;
use garnish_core::kitchen_dataframe::mapped::{self, Cache, Progress, SourceState};

use crate::json::spool_json;
use crate::tables::with_columns;
use crate::zarr::spool_zarr;
use crate::{IoError, IoResult, TableFormat, read_table};

/// Where `workspace` keeps its column files: kitchen's `ProjectLayout::variables_dir` (a lib
/// crate reaches no kitchen-services, so the folder is named here too).
pub fn variables_dir(workspace: &Path) -> PathBuf {
    workspace.join(".garnish").join("variables")
}

/// `workspace`'s column files.
pub fn variables(workspace: &Path) -> Cache {
    Cache::new(variables_dir(workspace))
}

/// A file this large (bytes) is mapped, not read: `$GARNISH_MAP_ABOVE_MB` (512) megabytes.
fn map_above() -> u64 {
    std::env::var("GARNISH_MAP_ABOVE_MB")
        .ok()
        .and_then(|v| v.parse::<f64>().ok())
        .map_or(512_000_000, |mb| (mb * 1e6) as u64)
}

/// Reads the table at `path`; a large one is mapped from column files in `cache` ([`mapped`]): a
/// Parquet file's columns are made when first used, the other formats' when it is opened.
pub fn open_table(path: &Path, cache: &Cache, progress: &Progress) -> IoResult<Table> {
    // A Zarr folder's size is its files'
    let large = SourceState::of(path).is_some_and(|s| s.size > map_above());
    if large { map_table(path, cache, progress) } else { read_table(path) }
}

fn map_table(path: &Path, cache: &Cache, progress: &Progress) -> IoResult<Table> {
    let table = match TableFormat::of(path)? {
        TableFormat::Json => mapped::open_with(path, cache, progress, |c| spool_json(path, false, c)),
        TableFormat::Ndjson => mapped::open_with(path, cache, progress, |c| spool_json(path, true, c)),
        TableFormat::Zarr => mapped::open_with(path, cache, progress, |c| spool_zarr(path, c)),
        _ => mapped::open_now(path, cache, progress),
    };
    with_columns(
        table.map_err(|e| IoError::Invalid { path: path.display().to_string(), message: e.to_string() })?,
        path,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use garnish_core::{ColumnData, ColumnMeta, Role};

    /// Mapped, a table is the one read whole.
    #[test]
    fn a_mapped_table_is_the_one_read_whole() {
        let dir = std::env::temp_dir().join(format!("garnish-io-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut table = Table::from_columns(vec![
            ("day", ColumnData::Text(vec!["2024-01-02".into(), "2024-01-03".into()])),
            ("rate", ColumnData::F64(vec![1.5, 2.5])),
        ])
        .unwrap();
        table.set_meta("rate", ColumnMeta { role: Role::Measure, unit: Some("Hz".into()), label: None }).unwrap();
        let cache = variables(&dir);
        for name in ["t.csv", "t.tsv", "t.parquet", "t.ipc", "t.json", "t.ndjson", "t.zarr"] {
            let path = dir.join(name);
            crate::write_table(&table, &path).unwrap();
            let whole = open_table(&path, &cache, &Progress::default()).unwrap();
            let mapped = map_table(&path, &cache, &Progress::default()).unwrap();
            for t in [&whole, &mapped] {
                assert_eq!(t.values("rate").unwrap(), [Some(1.5), Some(2.5)], "{name}");
                assert_eq!(t.labels("day").unwrap(), ["2024-01-02", "2024-01-03"], "{name}");
                assert_eq!(t.axis_label("rate"), "rate (Hz)", "{name}");
            }
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// More records than a batch and a chunk, with gaps and a column that turns to text late.
    #[test]
    fn json_and_zarr_in_pieces_are_the_ones_read_whole() {
        let dir = std::env::temp_dir().join(format!("garnish-io-pieces-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cache = variables(&dir);
        let mut text = String::new();
        for i in 0..40_000 {
            text += &match i {
                7 => "{\"x\": null, \"late\": 1}\n".to_string(),
                39_999 => "{\"x\": 2, \"late\": \"word\", \"new\": true}\n".into(),
                _ => format!("{{\"x\": {i}.5, \"late\": {i}}}\n"),
            };
        }
        let (lines, list) = (dir.join("a.ndjson"), dir.join("a.json"));
        std::fs::write(&lines, &text).unwrap();
        std::fs::write(&list, format!("[{}]", text.trim().replace('\n', ","))).unwrap();
        let zarr = dir.join("a.zarr");
        let n = 300_000;
        let big = Table::from_columns(vec![
            ("x", ColumnData::F64((0..n).map(f64::from).collect())),
            ("s", ColumnData::Text((0..n).map(|i| format!("r{i}")).collect())),
        ])
        .unwrap();
        crate::write_table(&big, &zarr).unwrap();
        for path in [&lines, &list, &zarr] {
            let (whole, pieces) = (read_table(path).unwrap(), map_table(path, &cache, &Progress::default()).unwrap());
            assert_eq!(whole.names(), pieces.names(), "{path:?}");
            for c in whole.names() {
                if whole.is_numeric(&c) {
                    assert_eq!(whole.values(&c).unwrap(), pieces.values(&c).unwrap(), "{path:?} {c}");
                } else {
                    assert_eq!(whole.labels(&c).unwrap(), pieces.labels(&c).unwrap(), "{path:?} {c}");
                }
            }
        }
        assert_eq!(read_table(&lines).unwrap().labels("new").unwrap()[39_999], "true");
        std::fs::write(&list, "[{\"x\": 1}] more").unwrap();
        assert!(read_table(&list).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
