use thiserror::Error;

/// The error of garnish-core. Every crate's own error type wraps it
/// (`#[error(transparent)] Core(#[from] CoreError)`), so `?` works across the layers.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    /// A setting or argument that cannot work, said in words a user can act on.
    #[error("{0}")]
    InvalidConfig(String),
    /// A table, a column or a value that is not what the operation needs.
    #[error("{0}")]
    Table(String),
    /// Two shapes that must agree do not.
    #[error("shape mismatch: expected {expected:?}, got {got:?}")]
    ShapeMismatch { expected: Vec<usize>, got: Vec<usize> },
}

pub type CoreResult<T> = Result<T, CoreError>;
