//! Statistics and figures for scientific results, from Arrow and Polars tables.
//!
//! The library in one crate: `garnish::core` (types, errors, the compute layer), `garnish::ops`
//! (operations), `garnish::io` (formats), `garnish::pipeline` (graphs of operations as data) and
//! `garnish::session` (the document the app, the CLI and agents edit).
//!
//! ```no_run
//! garnish::init();
//! let scaled = garnish::ops::scale::scale(&[1.0f32, 2.0], garnish::ops::scale::Scale { factor: 2.0, offset: 0.0 });
//! assert_eq!(scaled, [2.0, 4.0]);
//! ```

pub use garnish_core as core;
pub use garnish_io as io;
pub use garnish_ops as ops;
pub use garnish_pipeline as pipeline;
pub use garnish_session as session;

pub use garnish_core::init;
