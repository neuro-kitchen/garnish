//! One plot of the session.

use std::collections::BTreeMap;

use garnish_pipeline::PlotKind;
use lienzo::{BracketLabel, PlotStyle};
use kitchen_contract::ParamValue;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// One view inside the Explore or Statistics dock: what it plots (its kind and columns, by the
/// roles of [`PlotKind::inputs`]), the steps before it, its test and its look.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ViewDoc {
    pub id: usize,
    /// The analysis this plot shows (Statistics); none: a free plot (Explore).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analysis: Option<usize>,
    pub kind: PlotKind,
    /// The `x` input: a second measure, a flow's source.
    pub x: Option<String>,
    /// The `y` input: the measure, a flow's weight.
    pub y: Option<String>,
    /// The `z` input (a 3-D scatter).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<String>,
    /// The `group` input: the categories, a flow's target.
    pub groups: Option<String>,
    /// Colour by this column, when not by the groups.
    pub color_by: Option<String>,
    /// Repeated measures: the subject column.
    pub pair_by: Option<String>,
    /// The `columns` input: the measures of the multi-column kinds.
    pub columns: Vec<String>,
    pub show_points: bool,
    pub show_ci: bool,
    /// Histogram / 2-D density bin count.
    #[serde(default = "default_bins")]
    pub bins: usize,
    /// Stacked rather than grouped bars.
    #[serde(default)]
    pub stacked: bool,
    /// Steps run before plotting, which add columns (`garnish:pca`, `garnish:kmeans`).
    pub transforms: Vec<String>,
    /// The test attached to this view (`garnish:welch_anova`).
    pub test_id: String,
    /// Who computes it: `garnish`, or a `.garnish/ops/*.py` script id.
    pub provider: String,
    /// Whether to draw the test's brackets or fit lines on the plot.
    pub draw_overlay: bool,
    /// How significance brackets are labelled.
    #[serde(default)]
    pub bracket_style: BracketLabel,
    /// Its look: background, grid, axis lines, ticks, number format, legend, sizes.
    #[serde(default)]
    pub style: PlotStyle,
    /// Parameters of its steps and its test, by op id (k, components, correction, …).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub step_params: BTreeMap<String, BTreeMap<String, ParamValue>>,
}

fn default_bins() -> usize {
    24
}

impl ViewDoc {
    /// A view `id` of `kind` with nothing mapped.
    pub fn new(id: usize, kind: PlotKind) -> Self {
        Self {
            id,
            analysis: None,
            kind,
            x: None,
            y: None,
            z: None,
            groups: None,
            color_by: None,
            pair_by: None,
            columns: Vec::new(),
            show_points: true,
            show_ci: false,
            bins: default_bins(),
            stacked: false,
            transforms: Vec::new(),
            test_id: String::new(),
            provider: "garnish".into(),
            draw_overlay: false,
            bracket_style: BracketLabel::default(),
            style: PlotStyle::default(),
            step_params: BTreeMap::new(),
        }
    }

    /// The column it maps to input `param` (`x`, `y`, `z`, `group`; `columns` joined by ", ").
    pub fn input(&self, param: &str) -> Option<String> {
        match param {
            "x" => self.x.clone(),
            "y" => self.y.clone(),
            "z" => self.z.clone(),
            "group" => self.groups.clone(),
            "columns" => (!self.columns.is_empty()).then(|| self.columns.join(", ")),
            _ => None,
        }
    }

    /// Maps input `param` to `column` (none: unmapped; `columns` takes a list joined by ",").
    pub fn set_input(&mut self, param: &str, column: Option<String>) {
        match param {
            "x" => self.x = column,
            "y" => self.y = column,
            "z" => self.z = column,
            "group" => self.groups = column,
            "columns" => {
                self.columns = column
                    .map(|c| c.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect())
                    .unwrap_or_default()
            }
            _ => {}
        }
    }

    /// Its name for people: the kind and its columns.
    pub fn title(&self) -> String {
        let y = self.y.as_deref().unwrap_or("value");
        let x = self.x.as_deref().unwrap_or("x");
        let k = self.kind.label();
        if self.kind.numeric_x() {
            return match &self.z {
                Some(z) if self.kind.input("z").is_some() => format!("3D {k} · {x}, {y}, {z}"),
                _ => format!("{k} · {y} vs {x}"),
            };
        }
        if self.kind.takes_columns() && !self.kind.uses_groups()
            || matches!(self.kind, PlotKind::Radar | PlotKind::Parallel)
        {
            return format!("{k} · {} cols", self.columns.len().max(1));
        }
        match self.groups.as_deref().filter(|_| self.kind.uses_groups()) {
            Some(g) => format!("{k} · {y} by {g}"),
            None => format!("{k} · {y}"),
        }
    }

    /// Its steps in words (`PCA → k-means`), from the ops' titles.
    pub fn steps_label(&self) -> String {
        let defs = garnish_pipeline::defs();
        let title = |id: &str| {
            defs.iter().find(|d| d.spec.id == id).map(|d| d.spec.title.clone()).unwrap_or_else(|| id.to_string())
        };
        let mut parts: Vec<String> = self.transforms.iter().map(|t| title(t)).collect();
        if !self.test_id.is_empty() {
            parts.push(title(&self.test_id));
        }
        parts.join(" → ")
    }
}
