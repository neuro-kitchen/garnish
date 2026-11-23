//! garnish pipelines: a graph of operations as data ([`PipelineSpec`]), versioned like every
//! document that outlives its code (ARCHITECTURE.md, Contracts), validated before it runs, and run
//! the same way by the app, the CLI (`garnish run spec.toml`), Python and an agent.

mod error;
#[cfg(feature = "run")]
pub mod run;
pub mod spec;

pub use error::{PipelineError, PipelineResult};
pub use spec::{Node, PipelineSpec, SCHEMA_VERSION};

/// The JSON Schema of [`PipelineSpec`] (`garnish spec --schema`; committed under docs/public/schemas).
pub fn spec_schema() -> schemars::Schema {
    schemars::schema_for!(PipelineSpec)
}
