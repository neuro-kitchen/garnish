//! `garnish._native.plot`: figures and charts drawn in Rust. The spec arrives as JSON (a figure
//! built in Python by `garnish.plot`, plotnine-style, or a gallery chart: `{"kind": "sankey", …}`),
//! the data as a table file.

use std::path::Path;

use garnish_plot::Drawing;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3_stub_gen::derive::gen_stub_pyfunction;

fn error(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}

/// `spec` drawn from the table file at `table`, as SVG.
fn draw(spec: &Drawing, table: &str) -> Result<String, String> {
    let data = garnish_io::read_table(Path::new(table)).map_err(|e| e.to_string())?;
    spec.svg(&data).map_err(|e| e.to_string())
}

/// The figure or chart (JSON spec) drawn from the table at `table` (.csv, .tsv, .parquet), as SVG.
#[gen_stub_pyfunction(module = "garnish._native.plot")]
#[pyfunction]
pub fn svg(py: Python<'_>, spec: &str, table: &str) -> PyResult<String> {
    let spec = Drawing::from_json(spec).map_err(error)?;
    let table = table.to_string();
    py.detach(move || draw(&spec, &table)).map_err(error)
}

/// The figure or chart drawn from `table` and written to `output` (.svg, .pdf or .png).
#[gen_stub_pyfunction(module = "garnish._native.plot")]
#[pyfunction]
pub fn save(py: Python<'_>, spec: &str, table: &str, output: &str) -> PyResult<()> {
    let spec = Drawing::from_json(spec).map_err(error)?;
    let (table, output) = (table.to_string(), output.to_string());
    py.detach(move || {
        let svg = draw(&spec, &table)?;
        garnish_io::protect_raw(Path::new(&table), Path::new(&output)).map_err(|e| e.to_string())?;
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
