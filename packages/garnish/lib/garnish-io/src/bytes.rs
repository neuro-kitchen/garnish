//! A table from a file's bytes, with no file system and no Polars: what a browser page's engine
//! reads the files the user picked with (garnish-engine-web). CSV/TSV, Parquet, Arrow IPC
//! (stream), JSON (an array of records) and NDJSON; the format by the name's extension. Columns
//! whose every value is a number are numbers (empty cells missing); the rest are text.

use std::collections::BTreeMap;

use garnish_core::Table;
use garnish_core::kitchen_dataframe::ColumnData;
use serde_json::Value;

/// The table in `bytes`, read as the format `name`'s extension says.
pub fn from_bytes(name: &str, bytes: &[u8]) -> Result<Table, String> {
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "csv" | "txt" => from_delimited(bytes, b','),
        "tsv" | "tab" => from_delimited(bytes, b'\t'),
        "parquet" | "pq" => {
            garnish_core::kitchen_dataframe::parquet::from_parquet(bytes.to_vec()).map_err(|e| e.to_string())
        }
        "arrow" | "ipc" | "feather" => Table::from_ipc(bytes).map_err(|e| e.to_string()),
        "json" => {
            let rows: Vec<serde_json::Map<String, Value>> = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
            from_records(rows)
        }
        "ndjson" | "jsonl" => {
            let text = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
            let rows = text
                .lines()
                .filter(|l| !l.trim().is_empty())
                .map(serde_json::from_str)
                .collect::<Result<Vec<_>, _>>()
                .map_err(|e| e.to_string())?;
            from_records(rows)
        }
        _ => Err(format!("{name}: a table is .csv, .tsv, .parquet, .arrow/.ipc/.feather, .json or .ndjson")),
    }
}

/// One row of delimited text, quotes honoured (`"a, b"`, `""` for a quote).
fn split(line: &str, sep: char) -> Vec<String> {
    let mut out = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '"' if quoted && chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            '"' => quoted = !quoted,
            c if c == sep && !quoted => out.push(std::mem::take(&mut cell)),
            c => cell.push(c),
        }
    }
    out.push(cell);
    out
}

fn from_delimited(bytes: &[u8], sep: u8) -> Result<Table, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| format!("not UTF-8 text: {e}"))?;
    let mut lines = text.lines().map(|l| l.trim_end_matches('\r')).filter(|l| !l.is_empty());
    let names = split(lines.next().ok_or("an empty file")?, sep as char);
    let mut cells: Vec<Vec<String>> = vec![Vec::new(); names.len()];
    for line in lines {
        let row = split(line, sep as char);
        for (i, column) in cells.iter_mut().enumerate() {
            column.push(row.get(i).cloned().unwrap_or_default());
        }
    }
    columns(names.into_iter().zip(cells).collect())
}

fn from_records(rows: Vec<serde_json::Map<String, Value>>) -> Result<Table, String> {
    let mut names: Vec<String> = Vec::new();
    for row in &rows {
        for k in row.keys() {
            if !names.contains(k) {
                names.push(k.clone());
            }
        }
    }
    let mut cells: BTreeMap<String, Vec<String>> =
        names.iter().map(|n| (n.clone(), Vec::with_capacity(rows.len()))).collect();
    for row in &rows {
        for n in &names {
            let v = match row.get(n) {
                None | Some(Value::Null) => String::new(),
                Some(Value::String(s)) => s.clone(),
                Some(other) => other.to_string(),
            };
            cells.get_mut(n).expect("a name").push(v);
        }
    }
    columns(
        names
            .into_iter()
            .map(|n| {
                let c = cells.remove(&n).unwrap_or_default();
                (n, c)
            })
            .collect(),
    )
}

/// Columns of text cells: numbers when every filled cell parses as one.
fn columns(cells: Vec<(String, Vec<String>)>) -> Result<Table, String> {
    let data: Vec<(String, ColumnData)> = cells
        .into_iter()
        .map(|(name, values)| {
            let numbers: Option<Vec<Option<f64>>> = values
                .iter()
                .map(|v| if v.trim().is_empty() { Some(None) } else { v.trim().parse::<f64>().ok().map(Some) })
                .collect();
            let column = match numbers {
                Some(n) if values.iter().any(|v| !v.trim().is_empty()) => ColumnData::OptF64(n),
                _ => ColumnData::Text(values),
            };
            (name, column)
        })
        .collect();
    Table::from_columns(data.iter().map(|(n, c)| (n.as_str(), c.clone())).collect()).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delimited_and_json_tables_read_from_bytes() {
        let t = from_bytes("a.csv", b"x,name\n1,\"a, b\"\n,c\n3.5,d\n").unwrap();
        assert_eq!(t.height(), 3);
        assert!(t.is_numeric("x"));
        assert_eq!(t.values("x").unwrap()[1], None);
        assert_eq!(t.labels("name").unwrap()[0], "a, b");
        let j = from_bytes("a.ndjson", b"{\"x\":1,\"g\":\"a\"}\n{\"x\":2}\n").unwrap();
        assert_eq!((j.height(), j.is_numeric("x")), (2, true));
        let p = garnish_core::kitchen_dataframe::parquet::to_parquet(&t, Default::default()).unwrap();
        assert_eq!(from_bytes("a.parquet", &p).unwrap().height(), 3);
        assert!(from_bytes("a.xlsx", b"").is_err());
    }
}
