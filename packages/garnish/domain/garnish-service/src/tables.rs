//! Tables kept open for screens: each a raw table (read once, kept by path) with the session's
//! curation steps applied, under an id that is the same for the same file and steps. A screen
//! asks for rows by range, sorted and filtered by its [`RowView`]; the row order of a view is
//! worked out once and kept.

use std::collections::{BTreeSet, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use garnish_core::kitchen_dataframe::{Only, rows_in_order};
use garnish_core::{ColumnData, CurationStep, CurationStepReport, Table, apply_curation};
use kitchen_client::{TableColumn, TableInfo};
use serde::{Deserialize, Serialize};

/// The column each range adds: every row's number in the table (for selection and row marks).
pub const ROW: &str = "__row";
/// Text columns with more distinct values than this are not counted (`levels` says none).
const MAX_LEVELS: usize = 10_000;

/// How a screen sorts and filters the rows it asks for (`table.range`'s `view`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct RowView {
    /// Sorted by a column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<SortBy>,
    /// Only the rows whose column reads a value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub only: Option<OnlyValue>,
}

/// A sort.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SortBy {
    pub column: String,
    #[serde(default)]
    pub descending: bool,
}

/// A filter on one value.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct OnlyValue {
    pub column: String,
    pub value: String,
}

/// What the steps of an open table did, in [`TableInfo::extra`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Extra {
    /// The raw file's state when read (null for an example or a made table).
    #[serde(default)]
    pub source: serde_json::Value,
    /// Each curation step's report.
    #[serde(default)]
    pub reports: Vec<CurationStepReport>,
    /// Columns the steps made.
    #[serde(default)]
    pub derived: Vec<String>,
    /// Distinct values of each text column (up to a limit).
    #[serde(default)]
    pub levels: HashMap<String, usize>,
    /// Where it came from (the path, or the table it was made from).
    #[serde(default)]
    pub path: String,
}

impl Extra {
    /// An open table's extra, from its info.
    pub fn of(info: &TableInfo) -> Self {
        serde_json::from_value(info.extra.clone()).unwrap_or_default()
    }
}

/// One open table.
pub(crate) struct Open {
    pub info: TableInfo,
    pub table: Table,
    /// Row orders of the views asked for.
    orders: HashMap<RowView, Arc<Vec<usize>>>,
}

/// The id of `what` (a path, or a table and what was done to it) with `steps`.
pub(crate) fn id_of(kind: &str, what: &str, steps: &str) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (what, steps).hash(&mut h);
    format!("{kind}-{:016x}", h.finish())
}

/// The curation steps in `steps` (null: none).
pub(crate) fn steps_of(steps: &serde_json::Value) -> Result<Vec<CurationStep>, String> {
    if steps.is_null() {
        return Ok(Vec::new());
    }
    serde_json::from_value(steps.clone()).map_err(|e| format!("not curation steps: {e}"))
}

impl Open {
    /// `raw` after `steps`, named `name`, as `id`.
    pub(crate) fn curated(
        id: String,
        name: &str,
        path: &str,
        raw: &Table,
        steps: &[CurationStep],
        source: serde_json::Value,
    ) -> Self {
        let out = apply_curation(raw, steps);
        let extra = Extra {
            source,
            reports: out.reports,
            derived: out.derived_columns,
            levels: HashMap::new(),
            path: path.into(),
        };
        Self::new(id, name, out.table, extra)
    }

    /// `table` as `id`.
    pub(crate) fn new(id: String, name: &str, table: Table, mut extra: Extra) -> Self {
        let columns = table
            .names()
            .into_iter()
            .map(|n| {
                let meta = table.meta(&n);
                TableColumn {
                    dtype: table.data_type(&n).map(|t| t.to_string()).unwrap_or_default(),
                    numeric: table.is_numeric(&n),
                    role: meta.role.as_str().into(),
                    unit: meta.unit,
                    label: meta.label,
                    name: n,
                }
            })
            .collect::<Vec<_>>();
        for c in columns.iter().filter(|c| !c.numeric) {
            if let Ok(labels) = table.labels(&c.name) {
                let distinct: BTreeSet<&String> = labels.iter().take(1_000_000).collect();
                if distinct.len() <= MAX_LEVELS {
                    extra.levels.insert(c.name.clone(), distinct.len());
                }
            }
        }
        let info = TableInfo {
            id,
            name: name.into(),
            rows: table.height() as u64,
            columns,
            extra: serde_json::to_value(extra).unwrap_or_default(),
        };
        Self { info, table, orders: HashMap::new() }
    }

    /// The view's rows in order (none: the table's own order).
    fn order(&mut self, view: &RowView) -> Result<Option<Arc<Vec<usize>>>, String> {
        if view.sort.is_none() && view.only.is_none() {
            return Ok(None);
        }
        if let Some(o) = self.orders.get(view) {
            return Ok(Some(o.clone()));
        }
        let only = view.only.as_ref().map(|o| Only { column: &o.column, value: &o.value });
        let rows = match &view.sort {
            Some(s) => rows_in_order(&self.table, &s.column, s.descending, only).map_err(|e| e.to_string())?,
            None => {
                let o = view.only.as_ref().expect("a filter");
                let labels = self.table.labels(&o.column).map_err(|e| e.to_string())?;
                labels.iter().enumerate().filter(|(_, l)| **l == o.value).map(|(r, _)| r).collect()
            }
        };
        // A few views are kept (a screen goes back and forth between them)
        if self.orders.len() >= 8 {
            self.orders.clear();
        }
        let rows = Arc::new(rows);
        self.orders.insert(view.clone(), rows.clone());
        Ok(Some(rows))
    }

    /// `len` rows of `view` from `start`, of `columns` (all when empty), with [`ROW`]: (rows in the
    /// view, Arrow IPC bytes).
    pub(crate) fn rows(
        &mut self,
        columns: &[String],
        start: u64,
        len: u64,
        view: &RowView,
    ) -> Result<(u64, Vec<u8>), String> {
        let order = self.order(view)?;
        let total = order.as_ref().map_or(self.table.height(), |o| o.len());
        let start = (start as usize).min(total);
        let end = (start + len as usize).min(total);
        let numbers: Vec<usize> = match &order {
            Some(o) => o[start..end].to_vec(),
            None => (start..end).collect(),
        };
        let piece = match &order {
            Some(_) => self.table.take(&numbers).map_err(|e| e.to_string())?,
            None => self.table.slice(start, end - start),
        };
        let piece = if columns.is_empty() {
            piece
        } else {
            let names: Vec<&str> = columns.iter().map(String::as_str).collect();
            piece.select(&names).map_err(|e| e.to_string())?
        };
        let row = Table::from_columns(vec![(ROW, ColumnData::U64(numbers.iter().map(|r| *r as u64).collect()))])
            .map_err(|e| e.to_string())?;
        let piece = piece.with_columns_of(&row).map_err(|e| e.to_string())?;
        Ok((total as u64, piece.to_ipc().map_err(|e| e.to_string())?))
    }
}
