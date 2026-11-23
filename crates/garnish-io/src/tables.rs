//! Tables on disk: CSV, TSV and Parquet, chosen by extension, read whole (results and
//! measurements fit in memory; recordings and images stay with the tools that made them).
//!
//! A column's role, unit and label ([`garnish_core::ColumnMeta`]) live in a sidecar beside the
//! table, `<table>.columns.json`, so they survive every format alike and a table written by
//! another tool can be described without being rewritten.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};

use garnish_core::polars::prelude::*;
use garnish_core::{ColumnMeta, Table};

use crate::{IoError, IoResult};

/// The table formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableFormat {
    Csv,
    Tsv,
    Parquet,
}

impl TableFormat {
    /// The format of `path`, by its extension.
    pub fn of(path: &Path) -> IoResult<Self> {
        match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
            Some("csv") => Ok(Self::Csv),
            Some("tsv" | "tab") => Ok(Self::Tsv),
            Some("parquet" | "pq") => Ok(Self::Parquet),
            _ => Err(IoError::Invalid {
                path: path.display().to_string(),
                message: "a table is .csv, .tsv or .parquet".into(),
            }),
        }
    }
}

/// Where the columns' roles, units and labels of the table at `path` live.
pub fn columns_path(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".columns.json");
    PathBuf::from(name)
}

fn invalid(path: &Path, e: impl std::fmt::Display) -> IoError {
    IoError::Invalid { path: path.display().to_string(), message: e.to_string() }
}

/// Reads the table at `path`, with its columns' sidecar when there is one.
pub fn read_table(path: &Path) -> IoResult<Table> {
    let frame = match TableFormat::of(path)? {
        TableFormat::Parquet => {
            let file = File::open(path).map_err(|source| IoError::File { path: path.display().to_string(), source })?;
            ParquetReader::new(file).finish().map_err(|e| invalid(path, e))?
        }
        format => {
            let separator = if format == TableFormat::Tsv { b'\t' } else { b',' };
            CsvReadOptions::default()
                .with_has_header(true)
                .with_parse_options(CsvParseOptions::default().with_separator(separator))
                .try_into_reader_with_file_path(Some(path.to_path_buf()))
                .map_err(|e| invalid(path, e))?
                .finish()
                .map_err(|e| invalid(path, e))?
        }
    };
    let mut table = Table::new(frame);
    let sidecar = columns_path(path);
    if sidecar.exists() {
        let text = std::fs::read_to_string(&sidecar)
            .map_err(|source| IoError::File { path: sidecar.display().to_string(), source })?;
        let columns: BTreeMap<String, ColumnMeta> = serde_json::from_str(&text).map_err(|e| invalid(&sidecar, e))?;
        for (column, meta) in columns {
            table.set_meta(&column, meta).map_err(|e| invalid(&sidecar, e))?;
        }
    }
    Ok(table)
}

/// Writes `table` to `path` (the format by its extension), and its columns' sidecar when any
/// column has a role, unit or label.
pub fn write_table(table: &Table, path: &Path) -> IoResult<()> {
    let file_error = |source| IoError::File { path: path.display().to_string(), source };
    let mut frame = table.frame().clone();
    let mut file = File::create(path).map_err(file_error)?;
    match TableFormat::of(path)? {
        TableFormat::Parquet => {
            ParquetWriter::new(&mut file).finish(&mut frame).map_err(|e| invalid(path, e))?;
        }
        format => {
            let separator = if format == TableFormat::Tsv { b'\t' } else { b',' };
            CsvWriter::new(&mut file).with_separator(separator).finish(&mut frame).map_err(|e| invalid(path, e))?;
        }
    }
    let columns: BTreeMap<String, ColumnMeta> = table
        .names()
        .into_iter()
        .map(|n| (table.meta(&n), n))
        .filter(|(m, _)| *m != ColumnMeta::default())
        .map(|(m, n)| (n, m))
        .collect();
    if !columns.is_empty() {
        let sidecar = columns_path(path);
        let json = serde_json::to_string_pretty(&columns).map_err(|e| invalid(&sidecar, e))?;
        std::fs::write(&sidecar, json + "\n")
            .map_err(|source| IoError::File { path: sidecar.display().to_string(), source })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use garnish_core::{ColumnData, Role};

    #[test]
    fn round_trips_with_roles_and_units_in_every_format() {
        let dir = std::env::temp_dir().join(format!("garnish-io-tables-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut table = Table::from_columns(vec![
            ("condition", ColumnData::Text(vec!["wt".into(), "ko".into()])),
            ("rate", ColumnData::F64(vec![1.5, 2.5])),
        ])
        .unwrap();
        table.set_meta("rate", ColumnMeta { role: Role::Measure, unit: Some("Hz".into()), label: None }).unwrap();
        for name in ["t.csv", "t.tsv", "t.parquet"] {
            let path = dir.join(name);
            write_table(&table, &path).unwrap();
            let back = read_table(&path).unwrap();
            assert_eq!(back.values("rate").unwrap(), [Some(1.5), Some(2.5)], "{name}");
            assert_eq!(back.labels("condition").unwrap(), ["wt", "ko"], "{name}");
            assert_eq!(back.axis_label("rate"), "rate (Hz)", "{name}");
        }
        assert!(TableFormat::of(Path::new("x.xlsx")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
