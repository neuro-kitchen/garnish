//! Tables: a table after its curation steps.

use garnish_core::{CurationStep, Table, apply_curation};

use super::common::{Params, err};
use crate::OpOutput;
use crate::params::str_param;

/// The ops of this file.
pub(super) const OPS: &[&str] = &["garnish:curate"];

pub(super) fn run(op_id: &str, p: &Params, t: &Table) -> Result<OpOutput, String> {
    match op_id {
        "garnish:curate" => {
            let text = str_param(p, "steps", "");
            let steps: Vec<CurationStep> =
                if text.trim().is_empty() { Vec::new() } else { serde_json::from_str(text).map_err(err)? };
            apply_curation(t, &steps).into_table(&steps).map(OpOutput::Table)
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}
