//! Figures: a figure or chart spec drawn over the table.

use garnish_core::Table;
use garnish_core::compute::ComputeTarget;
use lienzo::Drawing;

use super::common::{Params, err};
use crate::params::str_param;
use crate::{ColumnSteps, OpOutput};

/// The ops of this file.
pub(super) const OPS: &[&str] = &["garnish:plot"];

pub(super) fn run(op_id: &str, p: &Params, t: &Table, target: ComputeTarget) -> Result<OpOutput, String> {
    match op_id {
        "garnish:plot" => {
            let spec = str_param(p, "spec", "");
            let steps = str_param(p, "steps", "");
            let steps: ColumnSteps = if steps.trim().is_empty() {
                ColumnSteps::default()
            } else {
                serde_json::from_str(steps).map_err(err)?
            };
            let t = steps.run(t, target)?;
            let svg = Drawing::from_json(spec).and_then(|d| d.svg(&crate::plots::data(&t)?)).map_err(err)?;
            Ok(OpOutput::Figure { svg, spec_json: spec.to_string() })
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}
