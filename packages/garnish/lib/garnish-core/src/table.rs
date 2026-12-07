//! Tables: kitchen's [`Table`] (Arrow arrays with each column's role, unit and label), as every
//! neuro-kitchen app uses it. Operations and figures read it through plain vectors
//! ([`Table::values`], [`Table::labels`], [`Table::groups`]).

pub use kitchen_dataframe::{
    ColumnData, ColumnMeta, ColumnShape, ColumnSummary, Group, Role, SummarySpec, Table, TableError,
};

use crate::CoreError;

impl From<TableError> for CoreError {
    fn from(e: TableError) -> Self {
        Self::Table(e.to_string())
    }
}
