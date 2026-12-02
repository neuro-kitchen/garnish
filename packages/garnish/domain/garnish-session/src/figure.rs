//! A saved figure.

use garnish_core::Table;
use garnish_core::compute::ComputeTarget;
use garnish_plot::Drawing;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ViewDoc;

/// A figure kept in Figures: its drawing, and the view it was made from as it was then (the steps
/// that add the columns it draws).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FigureDoc {
    pub id: usize,
    pub title: String,
    #[serde(default)]
    pub subtitle: String,
    /// The view it was made from; none: the quick plot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<ViewDoc>,
    /// A figure of the grammar or a gallery chart.
    pub drawing: Drawing,
}

impl FigureDoc {
    /// The table it draws: `table` with its view's step columns. Blocking.
    pub fn table(&self, table: &Table, target: ComputeTarget) -> Result<Table, String> {
        match &self.view {
            Some(v) => v.column_steps().run(table, target),
            None => Ok(table.clone()),
        }
    }
}
