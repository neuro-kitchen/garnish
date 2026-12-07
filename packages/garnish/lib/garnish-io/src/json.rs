//! JSON tables: an array of records, or a record per line, read a record at a time.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead as _, BufReader};
use std::path::Path;
use std::sync::Arc;

use garnish_core::Table;
use garnish_core::kitchen_dataframe::arrow::array::{ArrayRef, Float64Array, LargeStringArray};
use garnish_core::kitchen_dataframe::arrow::datatypes::{DataType, Field};
use garnish_core::kitchen_dataframe::mapped::Columns;
use garnish_core::kitchen_dataframe::{TableError, TableResult};
use serde::de::{DeserializeSeed, Deserializer as _, Error as _, SeqAccess, Visitor};
use serde_json::{Map, Value};

use crate::tables::invalid;
use crate::{IoError, IoResult};

/// Records written at a time.
const BATCH: usize = 16_384;

type Row = Map<String, Value>;

/// Calls `f` with each record.
fn each_row(path: &Path, ndjson: bool, f: &mut dyn FnMut(Row) -> IoResult<()>) -> IoResult<()> {
    let file = File::open(path).map_err(|source| IoError::File { path: path.display().to_string(), source })?;
    let reader = BufReader::with_capacity(1 << 20, file);
    if ndjson {
        for line in reader.lines() {
            let line = line.map_err(|source| IoError::File { path: path.display().to_string(), source })?;
            if !line.trim().is_empty() {
                f(serde_json::from_str(line.trim()).map_err(|e| invalid(path, e))?)?;
            }
        }
        return Ok(());
    }
    struct Rows<'a>(&'a mut dyn FnMut(Row) -> IoResult<()>);
    impl<'de> Visitor<'de> for Rows<'_> {
        type Value = ();
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("a list of records")
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
            while let Some(row) = seq.next_element::<Row>()? {
                (self.0)(row).map_err(A::Error::custom)?;
            }
            Ok(())
        }
    }
    impl<'de> DeserializeSeed<'de> for Rows<'_> {
        type Value = ();
        fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
            d.deserialize_seq(self)
        }
    }
    let mut de = serde_json::Deserializer::from_reader(reader);
    (&mut de).deserialize_seq(Rows(f)).map_err(|e| invalid(path, e))?;
    de.end().map_err(|e| invalid(path, e))
}

/// The columns, in the order they first appear, and whether each holds only numbers.
struct Schema {
    names: Vec<String>,
    numeric: Vec<bool>,
    rows: usize,
}

fn schema(path: &Path, ndjson: bool, row_done: &mut dyn FnMut() -> IoResult<()>) -> IoResult<Schema> {
    let mut at: HashMap<String, usize> = HashMap::new();
    let mut out = Schema { names: Vec::new(), numeric: Vec::new(), rows: 0 };
    each_row(path, ndjson, &mut |row| {
        for (key, v) in &row {
            let i = match at.get(key) {
                Some(i) => *i,
                None => {
                    at.insert(key.clone(), out.names.len());
                    out.names.push(key.clone());
                    out.numeric.push(true);
                    out.names.len() - 1
                }
            };
            out.numeric[i] &= v.is_number() || v.is_null();
        }
        out.rows += 1;
        row_done()
    })?;
    if out.rows == 0 {
        return Err(invalid(path, "JSON table has no rows"));
    }
    Ok(out)
}

/// A column's next values.
enum Values {
    Number(Vec<f64>),
    Text(Vec<String>),
}

impl Values {
    fn of(numeric: bool) -> Self {
        if numeric { Self::Number(Vec::new()) } else { Self::Text(Vec::new()) }
    }

    fn push(&mut self, v: Option<Value>) {
        match self {
            Self::Number(all) => all.push(v.and_then(|v| v.as_f64()).unwrap_or(f64::NAN)),
            Self::Text(all) => all.push(match v {
                Some(Value::String(s)) => s,
                Some(Value::Null) | None => String::new(),
                Some(other) => other.to_string(),
            }),
        }
    }

    fn take(&mut self) -> ArrayRef {
        match self {
            Self::Number(all) => Arc::new(Float64Array::from(std::mem::take(all))),
            Self::Text(all) => Arc::new(LargeStringArray::from(std::mem::take(all))),
        }
    }
}

pub(crate) fn read_json_table(path: &Path, ndjson: bool) -> IoResult<Table> {
    let schema = schema(path, ndjson, &mut || Ok(()))?;
    let mut values: Vec<Values> = schema.numeric.iter().map(|n| Values::of(*n)).collect();
    each_row(path, ndjson, &mut |mut row| {
        for (name, v) in schema.names.iter().zip(&mut values) {
            v.push(row.remove(name));
        }
        Ok(())
    })?;
    let arrays = schema.names.iter().map(String::as_str).zip(values.iter_mut().map(Values::take)).collect();
    Table::from_arrays(arrays).map_err(|e| invalid(path, e))
}

/// As [`read_json_table`], into `out`: a batch of records is in memory at a time.
pub(crate) fn spool_json(path: &Path, ndjson: bool, out: &mut Columns) -> TableResult<()> {
    let bad = |e: IoError| TableError::Length(e.to_string());
    let stop = |e: TableError| IoError::Invalid { path: path.display().to_string(), message: e.to_string() };
    let progress = out.progress.clone();
    let cancelled = || if progress.cancelled() { Err(stop(TableError::Cancelled)) } else { Ok(()) };
    let schema = schema(path, ndjson, &mut || cancelled()).map_err(bad)?;
    let text = std::fs::metadata(path).map_or(0, |m| m.len());
    out.need(schema.rows as u64 * 8 * (schema.names.len() as u64 + 2) + 2 * text)?;
    let mut writers = Vec::with_capacity(schema.names.len());
    for (name, numeric) in schema.names.iter().zip(&schema.numeric) {
        writers.push(out.add(&Field::new(
            name,
            if *numeric { DataType::Float64 } else { DataType::LargeUtf8 },
            true,
        ))?);
    }
    let mut values: Vec<Values> = schema.numeric.iter().map(|n| Values::of(*n)).collect();
    let mut waiting = 0;
    each_row(path, ndjson, &mut |mut row| {
        cancelled()?;
        for (name, v) in schema.names.iter().zip(&mut values) {
            v.push(row.remove(name));
        }
        waiting += 1;
        if waiting == BATCH {
            waiting = 0;
            for (w, v) in writers.iter_mut().zip(&mut values) {
                w.push(&v.take()).map_err(stop)?;
            }
        }
        Ok(())
    })
    .map_err(bad)?;
    for (mut w, mut v) in writers.into_iter().zip(values) {
        w.push(&v.take())?;
        w.finish()?;
    }
    Ok(())
}

pub(crate) fn write_json_table(table: &Table, path: &Path, ndjson: bool) -> IoResult<()> {
    let names = table.names();
    let mut numeric: Vec<Option<Vec<Option<f64>>>> = Vec::with_capacity(names.len());
    let mut labels: Vec<Vec<String>> = Vec::with_capacity(names.len());
    for name in &names {
        numeric.push(if table.is_numeric(name) { table.values(name).ok() } else { None });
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
