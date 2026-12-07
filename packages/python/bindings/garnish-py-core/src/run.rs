//! `garnish.run(op, table, **params)`: any built-in op on a table file, through
//! `garnish-operations` (the same code the app, the CLI and a pipeline run). A result table comes
//! back as a dictionary of columns (numbers as floats, missing as NaN; text as strings); a figure
//! as `{"svg": …}`.

use std::collections::HashMap;
use std::path::Path;

use garnish::core::Table;
use garnish::core::compute::ComputeTarget;
use garnish_operations::{OpOutput, execute, parse_params};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pyo3_stub_gen::derive::gen_stub_pyfunction;

/// Runs op `op` (`"welch_anova"` or `"garnish:welch_anova"`) on the table at `table`, with
/// `params` as text (`{"value": "rate", "by": "condition"}`), typed by the op's parameters.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (op, table, params = HashMap::new()))]
pub fn run<'py>(
    py: Python<'py>,
    op: &str,
    table: &str,
    params: HashMap<String, String>,
) -> PyResult<Bound<'py, PyDict>> {
    let id = if op.contains(':') { op.to_string() } else { format!("garnish:{op}") };
    let pairs: Vec<(String, String)> = params.into_iter().collect();
    let typed = parse_params(&id, &pairs).map_err(PyValueError::new_err)?;
    let path = table.to_string();
    let out = py
        .detach(move || {
            let t = garnish::io::read_table(Path::new(&path)).map_err(|e| e.to_string())?;
            let target = ComputeTarget::from_env().unwrap_or(ComputeTarget::Cpu);
            execute(&id, &typed, &t, target)
        })
        .map_err(PyValueError::new_err)?;
    let d = PyDict::new(py);
    match out {
        OpOutput::Table(t) => columns(&d, &t)?,
        OpOutput::Figure { svg, spec_json } => {
            d.set_item("svg", svg)?;
            d.set_item("spec", spec_json)?;
        }
    }
    Ok(d)
}

/// `t`'s columns into `d`, in order.
fn columns(d: &Bound<'_, PyDict>, t: &Table) -> PyResult<()> {
    for name in t.names() {
        if t.is_numeric(&name) {
            let v: Vec<f64> = t
                .values(&name)
                .map_err(|e| PyValueError::new_err(e.to_string()))?
                .into_iter()
                .map(|x| x.unwrap_or(f64::NAN))
                .collect();
            d.set_item(name, v)?;
        } else {
            d.set_item(&name, t.labels(&name).map_err(|e| PyValueError::new_err(e.to_string()))?)?;
        }
    }
    Ok(())
}
