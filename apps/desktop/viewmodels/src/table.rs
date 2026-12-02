//! A loaded table: its columns, their roles and summaries, and a grid of its rows.

use std::path::PathBuf;

use garnish_core::kitchen_table::mapped::SourceState;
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

/// An open table in the Data workspace.
#[derive(Debug, Clone)]
pub struct LoadedTable {
    /// Unique per table read (a view keeps what it built from it until this changes).
    pub id: u64,
    pub name: String,
    pub path: Option<PathBuf>,
    /// The file as it was when it was read.
    pub source: Option<SourceState>,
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
        Self { id, name, path, source: None, is_example, table, columns, preview }
    }

    /// The file as it was before it was read (a change meanwhile is noticed).
    pub(crate) fn read_at(mut self, source: Option<SourceState>) -> Self {
        self.source = source;
        self
    }

    /// The table as the screen shows it, and its title: the first rows of one too large to show whole
    /// (the widget holds its cells in memory). Operations and figures use every row.
    pub fn for_display(&self) -> (String, Table) {
        const CELLS: usize = 20_000_000;
        let (rows, width) = (self.table.height(), self.table.width().max(1));
        let show = (CELLS / width).max(1000);
        if rows <= show {
            return (self.name.clone(), self.table.clone());
        }
        (format!("{} (first {show} of {rows} rows)", self.name), self.table.slice(0, show))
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
