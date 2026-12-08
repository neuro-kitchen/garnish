//! Source discovery, table inspection, and figure export for garnish workspaces.

use std::path::{Path, PathBuf};

use garnish_core::Table;
use garnish_io::{open_table, read_table, variables, write_table};
use garnish_data::PortType;
use lienzo::{Figure, render_svg};
use kitchen_contract::Format;
use serde_json::{Value, json};

/// File/folder extensions garnish recognizes as input tables.
pub const TABLE_EXTENSIONS: [&str; 11] =
    ["csv", "tsv", "tab", "parquet", "pq", "ipc", "arrow", "feather", "json", "ndjson", "zarr"];

/// Whether `path` is a table file or `.zarr` table folder garnish reads.
pub fn is_table_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .is_some_and(|e| TABLE_EXTENSIONS.contains(&e.as_str()) || e == "jsonl")
}

/// Format of a table file by extension.
pub fn table_format(path: &Path) -> Format {
    match path.extension().and_then(|e| e.to_str()).map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("csv") => Format("csv".into()),
        Some("tsv" | "tab") => Format("tsv".into()),
        Some("parquet" | "pq") => Format("parquet".into()),
        Some("ipc" | "arrow" | "feather") => Format("arrow-ipc".into()),
        Some("json") => Format("json".into()),
        Some("ndjson" | "jsonl") => Format("ndjson".into()),
        Some("zarr") => Format("zarr".into()),
        _ => PortType::Table.default_format(),
    }
}

/// Discovers table files (and `.zarr` folders) inside `folder` (non-recursive + 1 level deep, ignoring dot-folders).
pub fn discover_tables(folder: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(folder) else { return found };
    for entry in entries.filter_map(Result::ok) {
        let path = entry.path();
        let name = entry.file_name();
        if name.to_str().is_some_and(|s| s.starts_with('.')) {
            continue;
        }
        if is_table_path(&path) {
            found.push(path);
        } else if path.is_dir() {
            if let Ok(sub) = std::fs::read_dir(&path) {
                for sub_entry in sub.filter_map(Result::ok) {
                    let sp = sub_entry.path();
                    if is_table_path(&sp) {
                        found.push(sp);
                    }
                }
            }
        }
    }
    found.sort();
    found
}

/// JSON summary of a table file (`rows`, `columns`, and each column's `summary`).
pub fn describe_table(path: &Path) -> Result<Value, String> {
    let table = read_table(path).map_err(|e| e.to_string())?;
    let cols: Vec<Value> = table
        .names()
        .into_iter()
        .map(|name| {
            let meta = table.meta(&name);
            json!({
                "name": name,
                "label": table.axis_label(&name),
                "unit": meta.unit,
                "role": format!("{:?}", meta.role),
            })
        })
        .collect();
    Ok(json!({
        "path": path.display().to_string(),
        "rows": table.height(),
        "columns": cols,
        "summary": table.summary(&Default::default()).map_err(|e| e.to_string())?,
    }))
}

/// Reads a table from disk.
pub fn load_table(path: &Path) -> Result<Table, String> {
    read_table(path).map_err(|e| e.to_string())
}

/// Reads a table from disk; a large one is mapped from column files in the `.garnish` of `workspace`.
pub fn load_table_in(path: &Path, workspace: &Path) -> Result<Table, String> {
    open_table(path, &variables(workspace), &Default::default()).map_err(|e| e.to_string())
}

/// Writes a table to disk (Parquet, CSV, or TSV by extension).
pub fn save_table(table: &Table, path: &Path) -> Result<(), String> {
    write_table(table, path).map_err(|e| e.to_string())
}

/// Renders `figure` over `table` and exports to `.svg`, `.pdf`, or `.png`.
pub fn export_figure(figure: &Figure, table: &Table, output: &Path) -> Result<(), String> {
    // Arrow with each column's unit and label in its metadata (lienzo's axis titles)
    let data = lienzo::Data::from(table.to_batch().map_err(|e| e.to_string())?);
    let svg = render_svg(figure, &data).map_err(|e| e.to_string())?;
    lienzo::export::write(&svg, output).map_err(|e| e.to_string())
}
