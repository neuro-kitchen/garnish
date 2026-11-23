//! `garnish.ops`: operations on NumPy arrays. Every parameter's default is in the signature (the stub
//! shows it), as in the Rust `Default`s.

use numpy::{IntoPyArray, PyArrayDyn, PyArrayMethods as _, PyReadonlyArrayDyn, PyUntypedArrayMethods as _};
use pyo3::prelude::*;
use pyo3_stub_gen::derive::gen_stub_pyfunction;
use garnish::ops::scale::{Scale, scale as scale_values};

/// `x * factor + offset`, element-wise (float64; any shape).
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (x, *, factor = 1.0, offset = 0.0))]
pub fn scale<'py>(
    py: Python<'py>,
    x: PyReadonlyArrayDyn<'py, f64>,
    factor: f64,
    offset: f64,
) -> PyResult<Bound<'py, PyArrayDyn<f64>>> {
    let shape = x.shape().to_vec();
    let values: Vec<f64> = x.as_array().iter().copied().collect();
    let result = py.detach(move || scale_values(&values, Scale { factor, offset }));
    result.into_pyarray(py).reshape(shape)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(scale, m)?)?;
    Ok(())
}
