use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SessionError {
    #[error("{0}")]
    File(String),
    #[error("not a garnish session: {0}")]
    Invalid(String),
    #[error("session version {found} is newer than this garnish reads ({supported}): update garnish")]
    TooNew { found: u32, supported: u32 },
    #[error("no view '{0}'")]
    NoView(String),
    #[error("a view '{0}' exists already")]
    ViewExists(String),
    #[error("nothing to {0}")]
    NothingTo(&'static str),
}

pub type SessionResult<T> = Result<T, SessionError>;
