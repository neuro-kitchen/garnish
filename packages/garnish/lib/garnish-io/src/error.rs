use thiserror::Error;

use garnish_core::{CoreError, TableError};

#[derive(Debug, Error)]
pub enum IoError {
    #[error(transparent)]
    Core(#[from] CoreError),
    #[error("{path}: {source}")]
    File { path: String, source: std::io::Error },
    #[error("{path}: {message}")]
    Invalid { path: String, message: String },
    #[error("no format reads {path} (known: {known})")]
    NoFormat { path: String, known: String },
    #[error("unknown format '{name}' (known: {known})")]
    UnknownFormat { name: String, known: String },
}

pub type IoResult<T> = Result<T, IoError>;

impl From<TableError> for IoError {
    fn from(e: TableError) -> Self {
        Self::Core(e.into())
    }
}
