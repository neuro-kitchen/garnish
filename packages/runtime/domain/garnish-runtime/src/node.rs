//! Running one op: a built-in one, a Figure drawn from its settings, or a script's.

use std::collections::BTreeMap;

use garnish_core::Table;
use garnish_core::compute::ComputeTarget;
use garnish_pipeline::{OpOutput, execute};
use garnish_session::FigureSettings;
use kitchen_contract::ParamValue;

use crate::script::Scripts;

/// An op's outputs, by port name.
pub(crate) type Outputs = Vec<(String, OpOutput)>;

/// Runs `op` over its inputs (by port name).
pub(crate) fn run(
    op: &str,
    params: &BTreeMap<String, ParamValue>,
    inputs: &BTreeMap<String, Table>,
    scripts: &mut Scripts,
    target: ComputeTarget,
) -> Result<Outputs, String> {
    if op.starts_with("script:") {
        return scripts.run(op, params, inputs);
    }
    let table =
        inputs.get("table").or_else(|| inputs.values().next()).ok_or_else(|| format!("{op}: no input table"))?;
    let out = match figure_settings(op, params)? {
        Some(settings) => {
            garnish_pipeline::memory::check(op, params, table)?;
            let (drawing, t) = settings.draw(table, target)?;
            let svg = garnish_pipeline::plots::data(&t).and_then(|t| drawing.svg(&t)).map_err(|e| e.to_string())?;
            OpOutput::Figure { svg, spec_json: drawing.to_json().map_err(|e| e.to_string())? }
        }
        None => execute(op, params, table, target)?,
    };
    Ok(vec![("result".into(), out)])
}

/// A Figure node's settings. A `spec` is drawn as it is and wins over them.
fn figure_settings(op: &str, params: &BTreeMap<String, ParamValue>) -> Result<Option<FigureSettings>, String> {
    let text = |name: &str| match params.get(name) {
        Some(ParamValue::Text(s)) => s.trim(),
        _ => "",
    };
    if op != "garnish:plot" || !text("spec").is_empty() || text("view").is_empty() {
        return Ok(None);
    }
    serde_json::from_str(text("view")).map(Some).map_err(|e| format!("the figure's settings: {e}"))
}
