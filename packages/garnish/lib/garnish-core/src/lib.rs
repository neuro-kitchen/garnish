//! Core types of garnish: what every other crate shares, and nothing domain-specific.
//!
//! - [`Table`]: kitchen's table (Arrow arrays), with what statistics and figures need to know about
//!   each column (its [`Role`], unit and label). Read through plain accessors
//!   ([`Table::values`], [`Table::labels`], [`Table::groups`]).
//! - [`apply_curation`]: kitchen's table steps run in order; the engine is kitchen-table's.
//! - `polars`: Polars, for `garnish-io`'s CSV and Arrow IPC files only (not in a browser).
//! - [`input`]: what a column input asks for ([`input::InputRole`]), shared by operations and plots.
//! - [`Shape`]: the dimensions of array data (the generic formats of `garnish-io`).
//! - [`CoreError`] / [`CoreResult`]: the error every crate's own error wraps.
//! - [`init`]: called first by every front end (CLI, app, Python module, web worker).
//!
//! Keep it small: a concept belongs here only when every layer above needs it. Domain concepts go
//! to `garnish-plot`, formats to `garnish-io` (ARCHITECTURE.md).

mod curation;
mod error;
pub mod input;
mod shape;
mod table;

pub use curation::{
    ArithOp, CurationOpKind, CurationOutput, CurationStep, CurationStepReport, FilterCmp, apply_curation,
};
pub use error::{CoreError, CoreResult};
pub use shape::Shape;
pub use table::{ColumnData, ColumnMeta, ColumnShape, ColumnSummary, Group, Role, SummarySpec, Table, TableError};

/// The dataframe crate itself (its engines, its Arrow).
pub use kitchen_dataframe;

/// The compute layer (CubeCL backends, device lifetime, launch geometry, autotune helpers).
pub use kitchen_compute as compute;

/// Polars, as garnish builds it (CSV, Arrow IPC): the only crate that names it.
#[cfg(not(target_family = "wasm"))]
pub use polars;

/// The prefix of garnish's environment variables (`GARNISH_*`).
pub const ENV_PREFIX: &str = "GARNISH";

/// Start-up of every front end, before anything else: configures `kitchen-compute`'s environment
/// prefix (`GARNISH_BACKEND`, `GARNISH_TEST_BACKENDS`).
pub fn init() {
    kitchen_compute::set_env_prefix(ENV_PREFIX);
}
