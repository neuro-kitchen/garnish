//! An open table, as the screens know it: a handle to the runtime's table, its columns and their
//! roles; and grids of small result tables.

use std::path::PathBuf;

use garnish_core::{Role, Table};
use kitchen_client::TableInfo;

/// A role's word on a column's tag.
pub fn role_label(role: Role) -> &'static str {
    match role {
        Role::Measure => "Measure",
        Role::Group => "Group",
        Role::Id => "Id",
        Role::Other => "Other",
    }
}

/// Formatted tabular grid ready for GPUI rendering (headers + stringified rows).
#[derive(Debug, Clone)]
pub struct TableGrid {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub total_rows: usize,
}

impl TableGrid {
    pub fn from_table(table: &Table, max_rows: usize) -> Self {
        let headers = table.names();
        let total_rows = table.height();
        let take = total_rows.min(max_rows);
        // Only those rows are read
        let table = &table.slice(0, take);
        let cols_data: Vec<Vec<String>> = headers
            .iter()
            .map(|name| {
                if let Some(vals) = table.is_numeric(name).then(|| table.values(name).ok()).flatten() {
                    vals.into_iter()
                        .take(take)
                        .map(|v| match v {
                            Some(x) if x.is_finite() => format_num(x),
                            Some(_) => "NaN".into(),
                            None => "—".into(),
                        })
                        .collect()
                } else if let Ok(labels) = table.labels(name) {
                    labels.into_iter().take(take).collect()
                } else {
                    vec!["—".into(); take]
                }
            })
            .collect();

        let mut rows = Vec::with_capacity(take);
        for r in 0..take {
            rows.push(cols_data.iter().map(|c| c.get(r).cloned().unwrap_or_default()).collect());
        }
        Self { headers, rows, total_rows }
    }
}

pub(crate) fn format_num(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let abs = x.abs();
    if abs >= 1e5 || abs < 1e-3 {
        format!("{x:.3e}")
    } else if (x - x.round()).abs() < 1e-9 {
        format!("{:.0}", x)
    } else {
        format!("{x:.3}")
    }
}

/// An open table in the Data workspace: a handle. The table itself stays with the runtime (this
/// process's on the desktop, `garnish serve`'s or the page's engine in a browser); a screen asks it
/// for the rows it shows ([`LoadedTable::handle`] in `table.range`) and for finished work.
#[derive(Debug, Clone)]
pub struct LoadedTable {
    /// Unique per table opened here (a view keeps what it built from it until this changes).
    pub id: u64,
    /// The runtime's id of the open table.
    pub handle: String,
    pub name: String,
    /// The file it was read from (none for an example).
    pub path: Option<PathBuf>,
    /// What the runtime opened (`example:iris`, or the file's path).
    pub opened: String,
    /// The file as it was when it was read (kitchen-table's `SourceState` as JSON; null when
    /// unknown).
    pub source: serde_json::Value,
    pub is_example: bool,
    pub columns: Vec<ColumnSummary>,
    /// Its headers and row count (no rows: a screen asks for them).
    pub preview: TableGrid,
    /// Distinct values of each text column, as the runtime counted them.
    pub levels: std::collections::HashMap<String, usize>,
    /// What each curation step did (for a table opened with steps).
    pub reports: Vec<garnish_core::CurationStepReport>,
    /// Columns the steps made.
    pub derived: Vec<String>,
}

impl LoadedTable {
    /// The handle of the table the runtime opened (`info`) from `opened`.
    pub fn from_info(info: &TableInfo, opened: &str, path: Option<PathBuf>, is_example: bool) -> Self {
        let extra = garnish_service::Extra::of(info);
        let columns: Vec<ColumnSummary> = info
            .columns
            .iter()
            .map(|c| ColumnSummary {
                name: c.name.clone(),
                is_numeric: c.numeric,
                role: Role::parse(&c.role).unwrap_or_default(),
                unit: c.unit.clone(),
                label: c.label.clone(),
            })
            .collect();
        let preview = TableGrid {
            headers: columns.iter().map(|c| c.name.clone()).collect(),
            rows: Vec::new(),
            total_rows: info.rows as usize,
        };
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self {
            id,
            handle: info.id.clone(),
            name: info.name.clone(),
            path,
            opened: opened.to_string(),
            source: extra.source,
            is_example,
            columns,
            preview,
            levels: extra.levels,
            reports: extra.reports,
            derived: extra.derived,
        }
    }

    /// Its rows.
    pub fn rows(&self) -> usize {
        self.preview.total_rows
    }

    /// Column `name`.
    pub fn column(&self, name: &str) -> Option<&ColumnSummary> {
        self.columns.iter().find(|c| c.name == name)
    }

    /// Distinct values of text column `name` (0 when not counted, or a number column).
    pub fn levels(&self, name: &str) -> usize {
        self.levels.get(name).copied().unwrap_or(0)
    }

    /// Column `name` as an axis says it: its label, else its name, with its unit.
    pub fn axis_label(&self, name: &str) -> String {
        let Some(c) = self.column(name) else { return name.to_string() };
        let base = c.label.clone().filter(|l| !l.is_empty()).unwrap_or_else(|| c.name.clone());
        match c.unit.as_deref().filter(|u| !u.is_empty()) {
            Some(u) => format!("{base} ({u})"),
            None => base,
        }
    }

    /// The columns' roles, units and labels again, from the runtime's description of the table.
    pub fn refresh_columns(&mut self, info: &TableInfo) {
        for c in &mut self.columns {
            if let Some(i) = info.columns.iter().find(|i| i.name == c.name) {
                c.role = Role::parse(&i.role).unwrap_or_default();
                c.unit = i.unit.clone();
                c.label = i.label.clone();
            }
        }
    }
}

/// Summary of one column in the active table.
#[derive(Debug, Clone)]
pub struct ColumnSummary {
    pub name: String,
    pub is_numeric: bool,
    pub role: Role,
    pub unit: Option<String>,
    /// How an axis names it, when not by its name.
    pub label: Option<String>,
}
