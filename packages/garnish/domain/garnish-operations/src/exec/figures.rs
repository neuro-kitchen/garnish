//! Figures: a figure spec drawn over the table.

use garnish_core::Table;
use garnish_plot::{Figure, render_svg};

use super::common::{Params, err};
use crate::OpOutput;
use crate::params::str_param;

/// The ops of this file.
pub(super) const OPS: &[&str] = &["garnish:plot"];

pub(super) fn run(op_id: &str, p: &Params, t: &Table) -> Result<OpOutput, String> {
    match op_id {
        "garnish:plot" => {
            let spec = str_param(p, "spec", "");
            let figure: Figure = serde_json::from_str(spec).map_err(|e| format!("invalid figure spec JSON: {e}"))?;
            let svg = render_svg(&figure, t).map_err(err)?;
            Ok(OpOutput::Figure { svg, spec_json: spec.to_string() })
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}
