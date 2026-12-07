//! A run's result tables: kept and opened by the runtime; only the first rows come to a screen.

use std::path::PathBuf;

use garnish_core::{ColumnData, Table};
use kitchen_client::{Caller, Request, Runtime};
use kitchen_contract::ContentId;

use crate::TableGrid;

/// The rows of a result that Analyses shows.
const SHOWN_ROWS: usize = 50;

/// A result table, kept by the runtime.
pub struct KeptResult {
    /// The runtime's table.
    pub handle: String,
    /// A test's statistic and p-value, else its size.
    pub line: String,
    /// Its first rows.
    pub grid: TableGrid,
    /// Those rows as a table.
    pub shown: Table,
    /// All its rows.
    pub total: usize,
}

impl KeptResult {
    /// The grid without the columns a test does not report (empty in every row). A longer
    /// result keeps them all: rows not shown may have values.
    pub fn trimmed_grid(&self) -> TableGrid {
        if self.total > SHOWN_ROWS {
            self.grid.clone()
        } else {
            TableGrid::from_table(&without_empty_columns(&self.shown), SHOWN_ROWS)
        }
    }
}

/// Output `name`, the result `id` (blocking): its table, opened in the runtime's folder. The file
/// is named by its content, so the same result is written once.
pub(crate) fn kept_result(rt: &dyn Runtime, caller: &Caller, name: &str, id: &ContentId) -> Result<KeptResult, String> {
    let path = PathBuf::from(format!(".garnish/tables/result-{}.parquet", id.as_str().replace(':', "-")));
    let open = || crate::calls::open_table(rt, caller, &path.display().to_string(), serde_json::Value::Null);
    let info = match open() {
        Ok(info) => info,
        Err(_) => {
            rt.call(caller, Request::ResultExport { id: id.clone(), path: path.clone() }).map_err(|e| e.to_string())?;
            open().map_err(|e| format!("{name} is not a table garnish can show: {e}"))?
        }
    };
    let page = crate::calls::table_rows(rt, caller, &info.id, None, None, 0, SHOWN_ROWS)?;
    let line = test_line(&page.table).unwrap_or_else(|| size_line(page.total, page.table.names().len()));
    let mut grid = TableGrid::from_table(&page.table, SHOWN_ROWS);
    grid.total_rows = page.total;
    Ok(KeptResult { handle: info.id, line, grid, shown: page.table, total: page.total })
}

/// A test's result table in one line: its statistic and p-value.
pub(crate) fn test_line(table: &Table) -> Option<String> {
    let first = |col: &str| table.values(col).ok().and_then(|v| v.into_iter().flatten().next());
    let (p, stat) = (first("p_value")?, first("statistic")?);
    let p = if p < 0.0001 { "p < 0.0001".to_string() } else { format!("p = {p:.4}") };
    Some(format!("statistic {stat:.3}, {p}"))
}

fn size_line(rows: usize, columns: usize) -> String {
    format!("{rows} rows · {columns} columns")
}

/// The table without the columns that are empty everywhere (missing numbers, empty text).
fn without_empty_columns(table: &Table) -> Table {
    let mut columns: Vec<(String, ColumnData)> = Vec::new();
    for name in table.names() {
        if table.is_numeric(&name) {
            let values = table.values(&name).unwrap_or_default();
            if values.iter().any(Option::is_some) {
                columns.push((name, ColumnData::F64(values.into_iter().map(|v| v.unwrap_or(f64::NAN)).collect())));
            }
        } else {
            let labels = table.labels(&name).unwrap_or_default();
            if labels.iter().any(|s| !s.is_empty()) {
                columns.push((name, ColumnData::Text(labels)));
            }
        }
    }
    Table::from_columns(columns.iter().map(|(n, d)| (n.as_str(), d.clone())).collect())
        .unwrap_or_else(|_| table.clone())
}
