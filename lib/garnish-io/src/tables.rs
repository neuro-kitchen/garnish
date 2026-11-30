//! Tables on disk: CSV, TSV, Parquet, Arrow IPC / Feather, JSON, NDJSON, and Zarr, chosen by
//! extension, read whole (results and measurements fit in memory; recordings and images stay with
//! the tools that made them).
//!
//! A column's role, unit and label ([`garnish_core::ColumnMeta`]) live in a sidecar beside the
//! table, `<table>.columns.json`, so they survive every format alike and a table written by
//! another tool can be described without being rewritten.

use std::collections::BTreeMap;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use garnish_core::polars::prelude::*;
use garnish_core::{ColumnData, ColumnMeta, Table};
use zarrs::array::{ArrayBuilder, DataType, FillValue};
use zarrs::filesystem::FilesystemStore;
use zarrs::group::GroupBuilder;

use crate::{IoError, IoResult};

/// Supported table formats.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableFormat {
    Csv,
    Tsv,
    Parquet,
    /// Arrow IPC / Feather (`.ipc`, `.arrow`, `.feather`).
    Ipc,
    /// JSON array of records (`.json`).
    Json,
    /// Newline-delimited JSON (`.ndjson`, `.jsonl`).
    Ndjson,
    /// Zarr v2/v3 directory group of 1-D column arrays (`.zarr`).
    Zarr,
}

impl TableFormat {
    /// The format of `path`, by its extension.
    pub fn of(path: &Path) -> IoResult<Self> {
        match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
            Some("csv") => Ok(Self::Csv),
            Some("tsv" | "tab") => Ok(Self::Tsv),
            Some("parquet" | "pq") => Ok(Self::Parquet),
            Some("ipc" | "arrow" | "feather") => Ok(Self::Ipc),
            Some("json") => Ok(Self::Json),
            Some("ndjson" | "jsonl") => Ok(Self::Ndjson),
            Some("zarr") => Ok(Self::Zarr),
            _ => Err(IoError::Invalid {
                path: path.display().to_string(),
                message: "a table is .csv, .tsv, .parquet, .ipc/.arrow/.feather, .json, .ndjson/.jsonl or .zarr".into(),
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

fn read_zarr_table(path: &Path) -> IoResult<Table> {
    let store = Arc::new(FilesystemStore::new(path).map_err(|e| invalid(path, e))?);
    let mut entries: Vec<String> = std::fs::read_dir(path)
        .map_err(|source| IoError::File { path: path.display().to_string(), source })?
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir() && !e.file_name().to_str().is_some_and(|s| s.starts_with('.')))
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .collect();
    entries.sort();
    if entries.is_empty() {
        return Err(invalid(path, "Zarr group contains no column arrays"));
    }
    let mut cols: Vec<(String, ColumnData)> = Vec::with_capacity(entries.len());
    for name in entries {
        let arr_path = format!("/{name}");
        let arr = zarrs::array::Array::open(store.clone(), &arr_path).map_err(|e| invalid(path, e))?;
        let shape = arr.shape();
        if shape.len() != 1 {
            return Err(invalid(path, format!("column `{name}` has rank {}, expected 1-D array", shape.len())));
        }
        let subset = zarrs::array_subset::ArraySubset::new_with_shape(shape.to_vec());
        let data = match arr.data_type() {
            DataType::Float64 => {
                let vals: Vec<f64> = arr.retrieve_array_subset_elements(&subset).map_err(|e| invalid(path, e))?;
                ColumnData::F64(vals)
            }
            DataType::Float32 => {
                let vals: Vec<f32> = arr.retrieve_array_subset_elements(&subset).map_err(|e| invalid(path, e))?;
                ColumnData::F64(vals.into_iter().map(f64::from).collect())
            }
            DataType::UInt64 => {
                let vals: Vec<u64> = arr.retrieve_array_subset_elements(&subset).map_err(|e| invalid(path, e))?;
                ColumnData::U64(vals)
            }
            DataType::UInt32 => {
                let vals: Vec<u32> = arr.retrieve_array_subset_elements(&subset).map_err(|e| invalid(path, e))?;
                ColumnData::U64(vals.into_iter().map(u64::from).collect())
            }
            DataType::Int64 => {
                let vals: Vec<i64> = arr.retrieve_array_subset_elements(&subset).map_err(|e| invalid(path, e))?;
                ColumnData::F64(vals.into_iter().map(|v| v as f64).collect())
            }
            DataType::Int32 => {
                let vals: Vec<i32> = arr.retrieve_array_subset_elements(&subset).map_err(|e| invalid(path, e))?;
                ColumnData::F64(vals.into_iter().map(f64::from).collect())
            }
            DataType::String => {
                let vals: Vec<String> = arr.retrieve_array_subset_elements(&subset).map_err(|e| invalid(path, e))?;
                ColumnData::Text(vals)
            }
            other => {
                return Err(invalid(path, format!("unsupported Zarr dtype {other:?} in column `{name}`")));
            }
        };
        cols.push((name, data));
    }
    let refs: Vec<(&str, ColumnData)> = cols.iter().map(|(n, d)| (n.as_str(), d.clone())).collect();
    Table::from_columns(refs).map_err(|e| invalid(path, e))
}

fn write_zarr_table(table: &Table, path: &Path) -> IoResult<()> {
    std::fs::create_dir_all(path).map_err(|source| IoError::File { path: path.display().to_string(), source })?;
    let store = Arc::new(FilesystemStore::new(path).map_err(|e| invalid(path, e))?);
    let group = GroupBuilder::new().build(store.clone(), "/").map_err(|e| invalid(path, e))?;
    group.store_metadata().map_err(|e| invalid(path, e))?;

    let height = table.height() as u64;
    let chunk = height.max(1);
    let subset = zarrs::array_subset::ArraySubset::new_with_shape(vec![height]);

    for name in table.names() {
        let arr_path = format!("/{name}");
        if let Ok(vals) = table.values(&name) {
            let f64s: Vec<f64> = vals.into_iter().map(|v| v.unwrap_or(f64::NAN)).collect();
            let arr = ArrayBuilder::new(vec![height], DataType::Float64, vec![chunk].try_into().map_err(|e| invalid(path, e))?, FillValue::from(f64::NAN))
                .build(store.clone(), &arr_path)
                .map_err(|e| invalid(path, e))?;
            arr.store_metadata().map_err(|e| invalid(path, e))?;
            if height > 0 {
                arr.store_array_subset_elements(&subset, &f64s).map_err(|e| invalid(path, e))?;
            }
        } else {
            let labels = table.labels(&name).map_err(|e| invalid(path, e))?;
            let arr = ArrayBuilder::new(vec![height], DataType::String, vec![chunk].try_into().map_err(|e| invalid(path, e))?, FillValue::from(""))
                .build(store.clone(), &arr_path)
                .map_err(|e| invalid(path, e))?;
            arr.store_metadata().map_err(|e| invalid(path, e))?;
            if height > 0 {
                arr.store_array_subset_elements(&subset, &labels).map_err(|e| invalid(path, e))?;
            }
        }
    }
    Ok(())
}

fn rows_from_json_objects(path: &Path, rows: &[serde_json::Map<String, serde_json::Value>]) -> IoResult<Table> {
    if rows.is_empty() {
        return Err(invalid(path, "JSON table has no rows"));
    }
    let mut col_names: Vec<String> = Vec::new();
    for row in rows {
        for key in row.keys() {
            if !col_names.contains(key) {
                col_names.push(key.clone());
            }
        }
    }
    let mut cols: Vec<(String, ColumnData)> = Vec::with_capacity(col_names.len());
    for name in col_names {
        let all_numeric = rows
            .iter()
            .filter_map(|r| r.get(&name))
            .filter(|v| !v.is_null())
            .all(|v| v.is_number());
        if all_numeric {
            let vals: Vec<f64> = rows
                .iter()
                .map(|r| r.get(&name).and_then(|v| v.as_f64()).unwrap_or(f64::NAN))
                .collect();
            cols.push((name, ColumnData::F64(vals)));
        } else {
            let vals: Vec<String> = rows
                .iter()
                .map(|r| match r.get(&name) {
                    Some(serde_json::Value::String(s)) => s.clone(),
                    Some(serde_json::Value::Null) | None => String::new(),
                    Some(other) => other.to_string(),
                })
                .collect();
            cols.push((name, ColumnData::Text(vals)));
        }
    }
    let refs: Vec<(&str, ColumnData)> = cols.iter().map(|(n, d)| (n.as_str(), d.clone())).collect();
    Table::from_columns(refs).map_err(|e| invalid(path, e))
}

fn read_json_table(path: &Path, ndjson: bool) -> IoResult<Table> {
    let text = std::fs::read_to_string(path)
        .map_err(|source| IoError::File { path: path.display().to_string(), source })?;
    let rows: Vec<serde_json::Map<String, serde_json::Value>> = if ndjson {
        text.lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|l| serde_json::from_str(l).map_err(|e| invalid(path, e)))
            .collect::<IoResult<Vec<_>>>()?
    } else {
        serde_json::from_str(&text).map_err(|e| invalid(path, e))?
    };
    rows_from_json_objects(path, &rows)
}

fn write_json_table(table: &Table, path: &Path, ndjson: bool) -> IoResult<()> {
    let names = table.names();
    let mut numeric: Vec<Option<Vec<Option<f64>>>> = Vec::with_capacity(names.len());
    let mut labels: Vec<Vec<String>> = Vec::with_capacity(names.len());
    for name in &names {
        numeric.push(table.values(name).ok());
        labels.push(table.labels(name).map_err(|e| invalid(path, e))?);
    }
    let mut rows: Vec<serde_json::Map<String, serde_json::Value>> = Vec::with_capacity(table.height());
    for r in 0..table.height() {
        let mut map = serde_json::Map::new();
        for (c, name) in names.iter().enumerate() {
            let val = match &numeric[c] {
                Some(nums) => match nums[r] {
                    Some(v) if v.is_finite() => serde_json::json!(v),
                    _ => serde_json::Value::Null,
                },
                None => serde_json::Value::String(labels[c][r].clone()),
            };
            map.insert(name.clone(), val);
        }
        rows.push(map);
    }
    let out = if ndjson {
        let mut s = String::new();
        for row in &rows {
            s.push_str(&serde_json::to_string(row).map_err(|e| invalid(path, e))?);
            s.push('\n');
        }
        s
    } else {
        serde_json::to_string_pretty(&rows).map_err(|e| invalid(path, e))? + "\n"
    };
    std::fs::write(path, out).map_err(|source| IoError::File { path: path.display().to_string(), source })
}

/// Reads the table at `path`, with its columns' sidecar when there is one.
pub fn read_table(path: &Path) -> IoResult<Table> {
    let format = TableFormat::of(path)?;
    let mut table = match format {
        TableFormat::Zarr => read_zarr_table(path)?,
        TableFormat::Json => read_json_table(path, false)?,
        TableFormat::Ndjson => read_json_table(path, true)?,
        TableFormat::Parquet | TableFormat::Ipc | TableFormat::Csv | TableFormat::Tsv => {
            let open_file =
                || File::open(path).map_err(|source| IoError::File { path: path.display().to_string(), source });
            let frame = match format {
                TableFormat::Parquet => ParquetReader::new(open_file()?).finish().map_err(|e| invalid(path, e))?,
                TableFormat::Ipc => IpcReader::new(open_file()?).finish().map_err(|e| invalid(path, e))?,
                TableFormat::Csv | TableFormat::Tsv => {
                    let separator = if format == TableFormat::Tsv { b'\t' } else { b',' };
                    CsvReadOptions::default()
                        .with_has_header(true)
                        .with_parse_options(CsvParseOptions::default().with_separator(separator))
                        .try_into_reader_with_file_path(Some(path.to_path_buf()))
                        .map_err(|e| invalid(path, e))?
                        .finish()
                        .map_err(|e| invalid(path, e))?
                }
                _ => unreachable!(),
            };
            Table::new(frame)
        }
    };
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
    let format = TableFormat::of(path)?;
    match format {
        TableFormat::Zarr => write_zarr_table(table, path)?,
        TableFormat::Json => write_json_table(table, path, false)?,
        TableFormat::Ndjson => write_json_table(table, path, true)?,
        TableFormat::Parquet | TableFormat::Ipc | TableFormat::Csv | TableFormat::Tsv => {
            let file_error = |source| IoError::File { path: path.display().to_string(), source };
            let mut frame = table.frame().clone();
            let mut file = File::create(path).map_err(file_error)?;
            match format {
                TableFormat::Parquet => {
                    ParquetWriter::new(&mut file).finish(&mut frame).map_err(|e| invalid(path, e))?;
                }
                TableFormat::Ipc => {
                    IpcWriter::new(&mut file).finish(&mut frame).map_err(|e| invalid(path, e))?;
                }
                TableFormat::Csv | TableFormat::Tsv => {
                    let separator = if format == TableFormat::Tsv { b'\t' } else { b',' };
                    CsvWriter::new(&mut file).with_separator(separator).finish(&mut frame).map_err(|e| invalid(path, e))?;
                }
                _ => unreachable!(),
            }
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
        for name in ["t.csv", "t.tsv", "t.parquet", "t.ipc", "t.feather", "t.json", "t.ndjson", "t.zarr"] {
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
