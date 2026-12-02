//! A saved figure.

use garnish_core::Table;
use garnish_core::compute::ComputeTarget;
use garnish_plot::{Drawing, ThemeName};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{PaletteSpec, ViewDoc};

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

/// A pipeline Figure node's settings (its `view` parameter): the view as Statistics edits it, the
/// palette and the theme. It is drawn over whatever table reaches the node.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FigureSettings {
    pub view: ViewDoc,
    pub palette: PaletteSpec,
    #[serde(default)]
    pub theme: ThemeName,
}

impl FigureSettings {
    /// The drawing, and the table it draws (its view's step columns included). Blocking.
    pub fn draw(&self, table: &Table, target: ComputeTarget) -> Result<(Drawing, Table), String> {
        let t = self.view.column_steps().run(table, target)?;
        let mut view = self.view.clone();
        self.palette.apply_background(&mut view.style);
        let mut drawing = view.drawing(&t, false, &self.palette.colors)?;
        drawing.set_theme(self.theme);
        Ok((drawing, t))
    }
}
