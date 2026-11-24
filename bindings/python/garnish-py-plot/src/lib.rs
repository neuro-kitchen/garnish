//! `garnish._native.plot`: figures drawn in Rust. The figure arrives as its JSON spec (built in
//! Python by `garnish.plot`, plotnine-style), the data as a table file.

use std::path::Path;

use garnish_plot::{Figure, render_svg};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3_stub_gen::derive::gen_stub_pyfunction;

fn error(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}

fn figure(spec: &str) -> PyResult<Figure> {
    serde_json::from_str(spec).map_err(|e| PyValueError::new_err(format!("not a garnish figure: {e}")))
}

/// The figure (JSON spec) drawn from the table at `table` (.csv, .tsv, .parquet), as SVG.
#[gen_stub_pyfunction(module = "garnish._native.plot")]
#[pyfunction]
pub fn svg(py: Python<'_>, spec: &str, table: &str) -> PyResult<String> {
    let figure = figure(spec)?;
    let table = table.to_string();
    py.detach(move || {
        let data = garnish_io::read_table(Path::new(&table)).map_err(|e| e.to_string())?;
        render_svg(&figure, &data).map_err(|e| e.to_string())
    })
    .map_err(error)
}

/// The figure drawn from `table` and written to `output` (.svg, .pdf or .png).
#[gen_stub_pyfunction(module = "garnish._native.plot")]
#[pyfunction]
pub fn save(py: Python<'_>, spec: &str, table: &str, output: &str) -> PyResult<()> {
    let figure = figure(spec)?;
    let (table, output) = (table.to_string(), output.to_string());
    py.detach(move || {
        let data = garnish_io::read_table(Path::new(&table)).map_err(|e| e.to_string())?;
        let svg = render_svg(&figure, &data).map_err(|e| e.to_string())?;
        garnish_plot::export::write(&svg, Path::new(&output)).map_err(|e| e.to_string())
    })
    .map_err(error)
}

/// Adds the `plot` submodule to the extension module `m`.
pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let sub = PyModule::new(m.py(), "plot")?;
    sub.add_function(wrap_pyfunction!(svg, &sub)?)?;
    sub.add_function(wrap_pyfunction!(save, &sub)?)?;
    m.add_submodule(&sub)?;
    Ok(())
}
