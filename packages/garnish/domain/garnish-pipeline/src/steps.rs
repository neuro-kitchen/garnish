//! Column steps before a plot (PCA, then k-means on its scores): each adds its columns to the
//! table, and the next works on the measures just added. Plain data, so a view, a saved figure and
//! a `garnish:plot` node of a pipeline carry the same steps.

use std::collections::BTreeMap;

use garnish_core::Table;
use garnish_core::compute::ComputeTarget;
use kitchen_contract::ParamValue;
use serde::{Deserialize, Serialize};

use crate::{OpOutput, execute};

/// One op that adds columns.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ColumnStep {
    /// The op's id.
    pub op: String,
    /// Its parameters.
    #[serde(default)]
    pub params: BTreeMap<String, ParamValue>,
}

/// Steps in order, and the measures the first one works on.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ColumnSteps {
    #[serde(default)]
    pub columns: Vec<String>,
    pub steps: Vec<ColumnStep>,
}

impl ColumnSteps {
    /// `table` with the steps' columns. Blocking.
    pub fn run(&self, table: &Table, target: ComputeTarget) -> Result<Table, String> {
        let mut t = table.clone();
        let mut feed = self.columns.clone();
        for step in &self.steps {
            let mut params = step.params.clone();
            if !feed.is_empty() {
                params.entry("columns".into()).or_insert_with(|| ParamValue::Text(feed.join(", ")));
            }
            let out = match execute(&step.op, &params, &t, target)? {
                OpOutput::Table(out) => out,
                OpOutput::Figure { .. } => return Err(format!("{} makes a figure, not columns", step.op)),
            };
            let added = out.names();
            t = t.with_columns_of(&out).map_err(|e| e.to_string())?;
            // The next step works on what this one added (scores), when it added measures
            if added.iter().all(|n| out.is_numeric(n)) && added.len() > 1 {
                feed = added;
            }
        }
        Ok(t)
    }
}
