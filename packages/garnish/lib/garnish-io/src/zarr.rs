//! Zarr tables: a folder of 1-D arrays, a column each, read a chunk at a time.

use std::path::Path;
use std::sync::Arc;

use garnish_core::kitchen_dataframe::arrow::array::{ArrayRef, Float64Array, LargeStringArray, UInt64Array};
use garnish_core::kitchen_dataframe::arrow::datatypes::{DataType, Field};
use garnish_core::kitchen_dataframe::mapped::Columns;
use garnish_core::kitchen_dataframe::{TableError, TableResult};
use garnish_core::{ColumnData, Table};
use zarrs::array::{Array, ArrayBuilder, data_type};
use zarrs::filesystem::FilesystemStore;
use zarrs::group::GroupBuilder;

use crate::tables::invalid;
use crate::{IoError, IoResult};

/// Rows in a chunk of a table written here.
const CHUNK: u64 = 262_144;

/// One column, read a chunk at a time.
struct Column {
    name: String,
    array: Array<FilesystemStore>,
    kind: Kind,
    rows: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    F64,
    F32,
    U64,
    U32,
    I64,
    I32,
    Text,
}

fn columns(path: &Path) -> IoResult<Vec<Column>> {
    let store = Arc::new(FilesystemStore::new(path).map_err(|e| invalid(path, e))?);
    let mut names: Vec<String> = std::fs::read_dir(path)
        .map_err(|source| IoError::File { path: path.display().to_string(), source })?
        .filter_map(Result::ok)
        .filter(|e| e.path().is_dir() && !e.file_name().to_str().is_some_and(|s| s.starts_with('.')))
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .collect();
    names.sort();
    if names.is_empty() {
        return Err(invalid(path, "Zarr group contains no column arrays"));
    }
    names
        .into_iter()
        .map(|name| {
            let array = Array::open(store.clone(), &format!("/{name}")).map_err(|e| invalid(path, e))?;
            let &[rows] = array.shape() else {
                return Err(invalid(
                    path,
                    format!("column `{name}` has rank {}, expected 1-D array", array.shape().len()),
                ));
            };
            let dt = array.data_type();
            let kinds = [
                (data_type::float64(), Kind::F64),
                (data_type::float32(), Kind::F32),
                (data_type::uint64(), Kind::U64),
                (data_type::uint32(), Kind::U32),
                (data_type::int64(), Kind::I64),
                (data_type::int32(), Kind::I32),
                (data_type::string(), Kind::Text),
            ];
            let kind = kinds.into_iter().find(|(t, _)| t == dt).map(|(_, k)| k);
            let kind =
                kind.ok_or_else(|| invalid(path, format!("unsupported Zarr dtype {dt:?} in column `{name}`")))?;
            Ok(Column { name, array, kind, rows })
        })
        .collect()
}

impl Column {
    /// The rows of each chunk.
    fn chunks(&self, path: &Path) -> IoResult<Vec<(u64, u64)>> {
        let mut out = Vec::new();
        let mut from = 0;
        for i in 0..self.array.chunk_grid_shape()[0] {
            if from >= self.rows {
                break;
            }
            let shape = self.array.chunk_shape(&[i]).map_err(|e| invalid(path, e))?;
            let to = (from + shape[0].get()).min(self.rows);
            out.push((from, to));
            from = to;
        }
        Ok(out)
    }

    fn part(&self, path: &Path, from: u64, to: u64) -> IoResult<ColumnData> {
        let range = [from..to];
        macro_rules! read {
            ($t:ty) => {
                self.array.retrieve_array_subset::<Vec<$t>>(&range).map_err(|e| invalid(path, e))?
            };
        }
        Ok(match self.kind {
            Kind::F64 => ColumnData::F64(read!(f64)),
            Kind::F32 => ColumnData::F64(read!(f32).into_iter().map(f64::from).collect()),
            Kind::U64 => ColumnData::U64(read!(u64)),
            Kind::U32 => ColumnData::U64(read!(u32).into_iter().map(u64::from).collect()),
            Kind::I64 => ColumnData::F64(read!(i64).into_iter().map(|v| v as f64).collect()),
            Kind::I32 => ColumnData::F64(read!(i32).into_iter().map(f64::from).collect()),
            Kind::Text => ColumnData::Text(read!(String)),
        })
    }
}

pub(crate) fn read_zarr_table(path: &Path) -> IoResult<Table> {
    let columns = columns(path)?;
    let data = columns.iter().map(|c| c.part(path, 0, c.rows)).collect::<IoResult<Vec<_>>>()?;
    Table::from_columns(columns.iter().map(|c| c.name.as_str()).zip(data).collect()).map_err(|e| invalid(path, e))
}

/// As [`read_zarr_table`], into `out`: a chunk of a column is in memory at a time.
pub(crate) fn spool_zarr(path: &Path, out: &mut Columns) -> TableResult<()> {
    let bad = |e: IoError| TableError::Length(e.to_string());
    let columns = columns(path).map_err(bad)?;
    if let Some(c) = columns.iter().find(|c| c.rows != columns[0].rows) {
        return Err(TableError::Length(format!(
            "column {} has {} values, {} has {}",
            c.name, c.rows, columns[0].name, columns[0].rows
        )));
    }
    out.need(columns.iter().map(|c| c.rows * 8).sum::<u64>() + columns[0].rows * 16)?;
    for c in &columns {
        let ty = match c.kind {
            Kind::Text => DataType::LargeUtf8,
            Kind::U64 | Kind::U32 => DataType::UInt64,
            _ => DataType::Float64,
        };
        let mut w = out.add(&Field::new(&c.name, ty, true))?;
        for (from, to) in c.chunks(path).map_err(bad)? {
            let array: ArrayRef = match c.part(path, from, to).map_err(bad)? {
                ColumnData::F64(v) => Arc::new(Float64Array::from(v)),
                ColumnData::U64(v) => Arc::new(UInt64Array::from(v)),
                ColumnData::Text(v) => Arc::new(LargeStringArray::from(v)),
                other => other.into_array(),
            };
            w.push(&array)?;
        }
        w.finish()?;
    }
    Ok(())
}

pub(crate) fn write_zarr_table(table: &Table, path: &Path) -> IoResult<()> {
    std::fs::create_dir_all(path).map_err(|source| IoError::File { path: path.display().to_string(), source })?;
    let store = Arc::new(FilesystemStore::new(path).map_err(|e| invalid(path, e))?);
    let group = GroupBuilder::new().build(store.clone(), "/").map_err(|e| invalid(path, e))?;
    group.store_metadata().map_err(|e| invalid(path, e))?;

    let height = table.height() as u64;
    let chunk = height.clamp(1, CHUNK);
    let range = [0..height];

    for name in table.names() {
        let arr_path = format!("/{name}");
        if let Some(vals) = table.is_numeric(&name).then(|| table.values(&name).ok()).flatten() {
            let f64s: Vec<f64> = vals.into_iter().map(|v| v.unwrap_or(f64::NAN)).collect();
            let arr = ArrayBuilder::new(vec![height], vec![chunk], data_type::float64(), f64::NAN)
                .build(store.clone(), &arr_path)
                .map_err(|e| invalid(path, e))?;
            arr.store_metadata().map_err(|e| invalid(path, e))?;
            if height > 0 {
                arr.store_array_subset(&range, f64s.as_slice()).map_err(|e| invalid(path, e))?;
            }
        } else {
            let labels = table.labels(&name).map_err(|e| invalid(path, e))?;
            let arr = ArrayBuilder::new(vec![height], vec![chunk], data_type::string(), "")
                .build(store.clone(), &arr_path)
                .map_err(|e| invalid(path, e))?;
            arr.store_metadata().map_err(|e| invalid(path, e))?;
            if height > 0 {
                arr.store_array_subset(&range, labels.as_slice()).map_err(|e| invalid(path, e))?;
            }
        }
    }
    Ok(())
}
