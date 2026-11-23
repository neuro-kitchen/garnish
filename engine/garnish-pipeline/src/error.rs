use thiserror::Error;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum PipelineError {
    #[error("pipeline spec version {found} is newer than this garnish reads ({supported}): update garnish")]
    TooNew { found: u32, supported: u32 },
    #[error("node '{0}' appears twice")]
    DuplicateNode(String),
    #[error("node '{node}' reads '{input}', which is neither a node nor the pipeline's input")]
    UnknownInput { node: String, input: String },
    #[error("the pipeline has a cycle through '{0}'")]
    Cycle(String),
    #[error("node '{node}': unknown operation '{op}' (known: {known})")]
    UnknownOp { node: String, op: String, known: String },
    #[error("node '{node}': parameter '{param}': {message}")]
    Parameter { node: String, param: String, message: String },
    /// The operation itself failed (too few values, a column that is not there).
    #[error("node '{node}': {message}")]
    Op { node: String, message: String },
}

pub type PipelineResult<T> = Result<T, PipelineError>;
