//! Garnish's built-in operations described to `kitchen-contract` ([`specs`]) and run over
//! [`Table`]s ([`execute`]).
//!
//! Every op has three parts that travel together: its contract (`OpSpec`: ports and parameters),
//! its [`Kind`] (what question it answers, for the guide: [`guide`]) and its explainer
//! ([`doc`]: Markdown shipped with the op, the same text the app, the docs and an agent show).
//!
//! | Kind | Ops |
//! |---|---|
//! | describe, normality | describe, shapiro_wilk, ks_normal |
//! | compare two | ttest, mann_whitney, ks_two; paired: ttest_paired, wilcoxon; one sample: ttest_one |
//! | compare many | anova, welch_anova, kruskal, anova_two_way; repeated: anova_rm |
//! | pairs (post hoc) | pairwise, tukey_hsd, dunn |
//! | relationship, models | correlation, linear_regression, poly_fit, curve_fit |
//! | survival | kaplan_meier, log_rank |
//! | clusters | kmeans, emeans, gmm, hdbscan, density_peaks, kde_merge |
//! | reductions | pca, ppca, ica |
//! | figures | plot |
//!
//! Clusters and reductions keep the table's rows: one label (or score) per row, missing where a
//! row had a missing value, so their output can join the table as derived columns.

//!
//! | File | What |
//! |---|---|
//! | [`catalog`] | every op's contract, kind and explainer, one file per family |
//! | `exec/` | running each op on a table, one file per family |
//! | [`guide`] | which test fits the data, and the checks shown with a result |
//! | [`memory`] | whether an op fits in memory, before it runs |
//! | [`roles`] | the columns each op takes, and the plots that show its question |
//! | [`plots`] | every plot garnish draws (family, inputs by role, grammar or gallery) and significance brackets from its tests |
//! | [`params`] | reading parameters, from a pipeline or `key=value` text |

pub mod catalog;
mod exec;
pub mod guide;
mod kind;
mod matrix;
pub mod memory;
pub mod params;
pub mod plots;
pub mod roles;
mod steps;

use garnish_core::Table;

pub use catalog::{OpDef, defs, doc, kind, specs};
pub use exec::execute;
pub use kind::Kind;
pub use params::parse_params;
pub use plots::brackets::significance_brackets;
pub use plots::{Family, PlotKind};
pub use steps::{ColumnStep, ColumnSteps};

/// Output produced by running a garnish op.
#[derive(Clone)]
pub enum OpOutput {
    Table(Table),
    Figure { svg: String, spec_json: String },
}
