//! A plot of either sort: a figure of the grammar or a gallery chart, read from one JSON spec (a
//! chart names its `kind`) and drawn the same way. The app, the CLI, Python and the
//! `garnish:plot` op all read specs here.

use garnish_core::Table;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

use crate::scene::Scene;
use crate::{Chart, Figure, PlotError, PlotResult, ThemeName};

/// How a plot is drawn.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(untagged)]
pub enum Drawing {
    /// A figure of the grammar (box, violin, bars, histogram, scatter, lines).
    Figure(Figure),
    /// A gallery chart (density, heatmap, treemap, sankey, 3-D scatter, …).
    Chart(Chart),
}

impl<'de> Deserialize<'de> for Drawing {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Self::from_value(serde_json::Value::deserialize(d)?).map_err(serde::de::Error::custom)
    }
}

impl Drawing {
    /// A figure's or a chart's spec. A chart names its `kind`; a figure has layers.
    pub fn from_json(text: &str) -> PlotResult<Self> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| PlotError::Figure(format!("not JSON: {e}")))?;
        Self::from_value(value)
    }

    /// [`Drawing::from_json`], of JSON already read.
    fn from_value(value: serde_json::Value) -> PlotResult<Self> {
        if value.get("kind").is_some() {
            serde_json::from_value(value)
                .map(Self::Chart)
                .map_err(|e| PlotError::Figure(format!("not a garnish chart: {e}")))
        } else {
            serde_json::from_value(value)
                .map(Self::Figure)
                .map_err(|e| PlotError::Figure(format!("not a garnish figure: {e}")))
        }
    }

    /// Its spec, as [`Drawing::from_json`] reads it.
    pub fn to_json(&self) -> PlotResult<String> {
        serde_json::to_string(self).map_err(|e| PlotError::Figure(e.to_string()))
    }

    /// As SVG over `table`, its spec kept in the SVG.
    pub fn svg(&self, table: &Table) -> PlotResult<String> {
        match self {
            Self::Figure(f) => crate::render_svg(f, table),
            Self::Chart(c) => crate::gallery::render_svg(c, table),
        }
    }

    /// As a scene of shapes over `table`, for a canvas.
    pub fn scene(&self, table: &Table) -> PlotResult<Scene> {
        match self {
            Self::Figure(f) => crate::build(f, table).map(|b| crate::layout::layout(&b, f)),
            Self::Chart(c) => crate::gallery::render(c, table),
        }
    }

    /// The theme it is drawn in.
    pub fn theme(&self) -> ThemeName {
        match self {
            Self::Figure(f) => f.theme,
            Self::Chart(c) => c.theme,
        }
    }

    /// The same plot in another theme.
    pub fn set_theme(&mut self, theme: ThemeName) {
        match self {
            Self::Figure(f) => f.theme = theme,
            Self::Chart(c) => c.theme = theme,
        }
    }

    /// The same plot at another size, in pixels.
    pub fn set_size(&mut self, width: f64, height: f64) {
        match self {
            Self::Figure(f) => (f.width, f.height) = (width, height),
            Self::Chart(c) => (c.width, c.height) = (width, height),
        }
    }
}
