//! Python bindings of the garnish library crates. Each module adds its functions to a submodule of
//! the `garnish._native` extension through [`register`]; the pure-Python package `garnish` arranges
//! them.

pub mod ops;
pub mod pipeline;

use pyo3::prelude::*;

/// Adds the `ops` and `pipeline` submodules to the extension module `m`.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    garnish::init();
    for (name, add) in [
        ("ops", ops::register as fn(&Bound<'_, PyModule>) -> PyResult<()>),
        ("pipeline", pipeline::register),
    ] {
        let sub = PyModule::new(m.py(), name)?;
        add(&sub)?;
        m.add_submodule(&sub)?;
    }
    Ok(())
}
