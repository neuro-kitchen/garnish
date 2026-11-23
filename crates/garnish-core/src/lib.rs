//! Core types of garnish: what every other crate shares, and nothing domain-specific.
//!
//! - [`Shape`]: the base data's dimensions.
//! - [`CoreError`] / [`CoreResult`]: the error every crate's own error wraps.
//! - [`init`]: called first by every front end (CLI, app, Python module, web worker).
//!
//! Keep it small: a concept belongs here only when every layer above needs it. Domain concepts go
//! to `garnish-plot`, formats to `garnish-io` (ARCHITECTURE.md).

mod error;
mod shape;

pub use error::{CoreError, CoreResult};
pub use shape::Shape;

/// The prefix of garnish's environment variables (`GARNISH_*`).
pub const ENV_PREFIX: &str = "GARNISH";

/// Start-up of every front end, before anything else: what the whole program needs set up once.
/// Nothing yet; front ends call it so adding something later reaches all of them.
pub fn init() {}
