//! Python bindings of the garnish library crates. Each module adds its functions to a submodule of
//! the `garnish._native` extension through [`register`]; the pure-Python package `garnish` arranges
//! them.

pub mod ops;
pub mod run;

use pyo3::prelude::*;

/// Adds the `ops` submodule to the extension module `m`.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    garnish::init();
    let sub = PyModule::new(m.py(), "ops")?;
    ops::register(&sub)?;
    sub.add_function(wrap_pyfunction!(run::run, &sub)?)?;
    m.add_submodule(&sub)?;
    Ok(())
}
