//! `garnish.pipeline`: pipeline specs from Python.

use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3_stub_gen::derive::gen_stub_pyfunction;
use garnish::pipeline::PipelineSpec;

/// The node ids of a pipeline spec (a JSON string) in the order they run; raises ValueError with
/// the reason when it cannot run.
#[gen_stub_pyfunction(module = "garnish._native.pipeline")]
#[pyfunction]
pub fn order(spec: &str) -> PyResult<Vec<String>> {
    let spec: PipelineSpec =
        serde_json::from_str(spec).map_err(|e| PyValueError::new_err(format!("not a pipeline spec: {e}")))?;
    let order = spec.order().map_err(|e| PyValueError::new_err(e.to_string()))?;
    Ok(order.into_iter().map(|n| n.id.clone()).collect())
}

/// The JSON Schema of pipeline specs, as a JSON string.
#[gen_stub_pyfunction(module = "garnish._native.pipeline")]
#[pyfunction]
pub fn schema() -> PyResult<String> {
    serde_json::to_string_pretty(&garnish::pipeline::spec_schema()).map_err(|e| PyValueError::new_err(e.to_string()))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(order, m)?)?;
    m.add_function(wrap_pyfunction!(schema, m)?)?;
    Ok(())
}
