//! garnish statistics, on the host. One concept per module (`mod.rs`); every operation has a test
//! in `tests/it/` that compares it with a reference (a direct computation, or SciPy's /
//! statsmodels' results kept as fixtures, `tests/fixtures/`).
//!
//! The statistics work on slices (`&[f64]`), so each formula is checked on its own; the
//! `*_table` functions apply them to a [`garnish_core::Table`] by group and return result tables.
//!
//! New operation: `cargo xtask new-op <name>` (writes the two files and registers them below).
//!
//! Every parameter has a visible default (a `Default` impl), never a constant inside a function.

mod error;

pub use error::{OpsError, OpsResult};

pub mod anova;
pub mod corrections;
pub mod correlation;
pub mod curve_fit;
pub mod describe;
pub mod dist;
pub mod nonparametric;
pub mod normality;
pub mod pairwise;
pub mod posthoc;
pub mod rank;
pub mod result;
pub mod survival;
pub mod ttest;
// xtask new-op: modules are registered above this line
