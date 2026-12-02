//! A loaded table: its columns, their roles and summaries, and a grid of its rows.

use std::path::PathBuf;

use garnish_core::{Role, Table};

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
        let cols_data: Vec<Vec<String>> = headers
            .iter()
            .map(|name| {
                if let Ok(vals) = table.values(name) {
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

/// An open table in the Data workspace.
#[derive(Debug, Clone)]
pub struct LoadedTable {
    /// Unique per table read (a view keeps what it built from it until this changes).
    pub id: u64,
    pub name: String,
    pub path: Option<PathBuf>,
    pub is_example: bool,
    pub table: Table,
    pub columns: Vec<ColumnSummary>,
    pub preview: TableGrid,
}

impl LoadedTable {
    pub fn from_table(name: String, path: Option<PathBuf>, is_example: bool, table: Table) -> Self {
        let columns = table
            .names()
            .into_iter()
            .map(|col| {
                let is_numeric = table.is_numeric(&col);
                let meta = table.meta(&col);
                ColumnSummary { name: col, is_numeric, role: meta.role, unit: meta.unit }
            })
            .collect();
        let preview = TableGrid::from_table(&table, 150);
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self { id, name, path, is_example, table, columns, preview }
    }

    /// Every column's values, for a table view: numbers for number columns, text for the rest
    /// (blocking: run it off the UI thread for a large table).
    pub fn column_values(&self) -> Vec<(String, Option<String>, ColumnValues)> {
        self.columns
            .iter()
            .map(|c| {
                let values = if c.is_numeric {
                    ColumnValues::Numbers(self.table.values(&c.name).unwrap_or_default())
                } else {
                    ColumnValues::Labels(
                        self.table
                            .labels(&c.name)
                            .unwrap_or_default()
                            .into_iter()
                            .map(|s| (!s.is_empty()).then_some(s))
                            .collect(),
                    )
                };
                (c.name.clone(), c.unit.clone(), values)
            })
            .collect()
    }

    pub fn refresh_columns(&mut self) {
        for c in &mut self.columns {
            let meta = self.table.meta(&c.name);
            c.role = meta.role;
            c.unit = meta.unit;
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
}

/// A column's values for a view: numbers, or text (`None`: missing).
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnValues {
    Numbers(Vec<Option<f64>>),
    Labels(Vec<Option<String>>),
}
