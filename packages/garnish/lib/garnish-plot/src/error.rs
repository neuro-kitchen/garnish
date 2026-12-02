//! Errors of figures.

use garnish_core::{CoreError, TableError};
use garnish_ops::OpsError;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum PlotError {
    /// The figure itself is wrong (no layers, a missing aesthetic).
    #[error("figure: {0}")]
    Figure(String),
    #[error(transparent)]
    Table(#[from] CoreError),
    #[error(transparent)]
    Ops(#[from] OpsError),
    /// Writing a figure to a file (PDF, PNG).
    #[error("export: {0}")]
    Export(String),
}

pub type PlotResult<T> = Result<T, PlotError>;

impl From<TableError> for PlotError {
    fn from(e: TableError) -> Self {
        Self::Table(e.into())
    }
}
