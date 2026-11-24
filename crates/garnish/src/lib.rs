//! Statistics and figures for scientific results, from Arrow and Polars tables.
//!
//! The library in one crate: `garnish::core` (types, errors, the compute layer), `garnish::ops`
//! (operations), `garnish::io` (formats), `garnish::pipeline` (graphs of operations as data) and
//! `garnish::session` (the document the app, the CLI and agents edit).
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
pub use garnish_pipeline as pipeline;
pub use garnish_session as session;

pub use garnish_core::init;
