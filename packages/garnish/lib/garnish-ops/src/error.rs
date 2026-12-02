use thiserror::Error;

use garnish_core::{CoreError, TableError};

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OpsError {
    #[error(transparent)]
    Core(#[from] CoreError),
    /// Too few values for the operation (a variance needs two).
    #[error("{op}: needs at least {need} values, got {got}")]
    TooFew { op: &'static str, need: usize, got: usize },
    /// A parameter outside the operation's domain, named with its value.
    #[error("{op}: {message}")]
    Parameter { op: &'static str, message: String },
}

pub type OpsResult<T> = Result<T, OpsError>;

impl From<TableError> for OpsError {
    fn from(e: TableError) -> Self {
        Self::Core(e.into())
    }
}
