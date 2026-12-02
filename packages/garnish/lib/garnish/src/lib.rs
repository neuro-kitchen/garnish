//! Statistics, linear algebra, clustering and figures for scientific results, from Arrow and
//! Polars tables.
//!
//! The pure library in one crate: `garnish::core` (types, errors, tables, `kitchen-compute`),
//! `garnish::ops` (statistics), `garnish::linalg` (GPU/CPU linear algebra, PCA, PPCA, FastICA),
//! `garnish::cluster` (GPU/CPU k-means, E-Means, HDBSCAN, GMM, Louvain bipartite clustering, k-NN,
//! density peaks, KDE merge), `garnish::io` (table formats), and `garnish::plot` (figures as a
//! grammar of graphics rendered in pure Rust).
//!
//! ```no_run
//! garnish::init();
//! let rates = [4.1, 5.0, 3.8, 6.2];
//! let summary = garnish::ops::describe::summarize(&rates, 0, Default::default()).unwrap();
//! assert_eq!(summary.n, 4);
//! ```

pub use garnish_core as core;
pub use garnish_io as io;
pub use garnish_ops as ops;
pub use garnish_plot as plot;
/// General math, shared by the projects (kitchen-math).
pub use kitchen_math::{cluster, linalg};

pub use garnish_core::init;
