use thiserror::Error;

use garnish_core::CoreError;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum OpsError {
    #[error(transparent)]
    Core(#[from] CoreError),
    /// A parameter outside the operation's domain, named with its value.
    #[error("{op}: {message}")]
    Parameter { op: &'static str, message: String },
}

pub type OpsResult<T> = Result<T, OpsError>;
