//! The gallery: plots that are not (yet) layers of the grammar, drawn straight to a [`Scene`] from a
//! [`Chart`] and a table. They take the same theme, [`PlotStyle`] and palette as a [`Figure`]
//! (crate::Figure), and their statistics come from `garnish-ops`, as the grammar's do.
//!
//! | Family | Kinds | File |
//! |---|---|---|
//! | Distribution | density, ridgeline, Q–Q | [`distribution`] |
//! | Correlation | heatmap, correlogram, 2-D density | [`matrix`] |
//! | Ranking | lollipop, circular bar, radar, parallel, grouped/stacked bar, word cloud | [`ranking`] |
//! | Part of a whole | pie, doughnut, treemap, waffle, circular packing | [`whole`] |
//! | Evolution | area, stacked area, stream | [`evolution`] |
//! | Hierarchy | dendrogram | [`hierarchy`] |
//! | Flow | sankey, chord, arc, network, edge bundling | [`flow`] |
//! | 3-D | scatter projection | [`projection`] |
//!
//! Every kind is drawn from columns the chart names: `y` the measure, `group` the categories,
//! `x` a second measure or the source of a flow, `columns` the measures of the multi-column kinds.

pub mod data;
pub mod distribution;
pub mod evolution;
pub mod flow;
pub mod frame;
pub mod hierarchy;
pub mod matrix;
pub mod projection;
pub mod ranking;
pub mod whole;

use garnish_core::Table;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::{PlotError, PlotResult};
use crate::scene::Scene;
use crate::spec::{PlotStyle, ThemeName};

/// A gallery plot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ChartKind {
    Density,
    Ridgeline,
    Qq,
    Heatmap,
    Correlogram,
    Density2d,
    Lollipop,
    CircularBar,
    Radar,
    Parallel,
    /// Grouped bars, or stacked with [`Chart::stacked`].
    GroupedStackedBar,
    Wordcloud,
    Pie,
    Doughnut,
    Treemap,
    Waffle,
    CircularPacking,
    Area,
    StackedArea,
    Streamchart,
    Dendrogram,
    Sankey,
    Chord,
    Arc,
    Network,
    EdgeBundling,
    /// Three measures (`x`, `y`, `z`) in an isometric projection.
    Scatter3d,
}

impl ChartKind {
    /// Every kind, in the gallery's order.
    pub const ALL: [ChartKind; 27] = [
        Self::Density,
        Self::Ridgeline,
        Self::Qq,
        Self::Heatmap,
        Self::Correlogram,
        Self::Density2d,
        Self::Lollipop,
        Self::CircularBar,
        Self::Radar,
        Self::Parallel,
        Self::GroupedStackedBar,
        Self::Wordcloud,
        Self::Pie,
        Self::Doughnut,
        Self::Treemap,
        Self::Waffle,
        Self::CircularPacking,
        Self::Area,
        Self::StackedArea,
        Self::Streamchart,
        Self::Dendrogram,
        Self::Sankey,
        Self::Chord,
        Self::Arc,
        Self::Network,
        Self::EdgeBundling,
        Self::Scatter3d,
    ];
}

/// The version of the chart format this code writes and reads.
pub const CHART_VERSION: u32 = 1;

/// What a gallery plot draws and how it looks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Chart {
    /// Its format's version (missing in charts written before it was kept: 1).
    #[serde(default = "chart_version")]
    pub schema_version: u32,
    pub kind: ChartKind,
    /// A second measure (2-D density, 3-D, area's x), or a flow's source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<String>,
    /// The measure; a flow's weight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<String>,
    /// The third measure of a 3-D scatter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<String>,
    /// The categories; a flow's target.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The measures of the multi-column kinds (empty: every numeric column).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub columns: Vec<String>,
    /// Bins per side of a 2-D density.
    #[serde(default = "default_bins")]
    pub bins: usize,
    /// Stacked rather than grouped bars.
    #[serde(default)]
    pub stacked: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default)]
    pub theme: ThemeName,
    #[serde(default)]
    pub style: PlotStyle,
    /// The colours of the categories, in order (empty: the theme's).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub palette: Vec<String>,
    #[serde(default = "default_width")]
    pub width: f64,
    #[serde(default = "default_height")]
    pub height: f64,
}

fn chart_version() -> u32 {
    CHART_VERSION
}

fn default_bins() -> usize {
    16
}

fn default_width() -> f64 {
    640.0
}

fn default_height() -> f64 {
    340.0
}

impl Chart {
    /// A chart of `kind` with nothing mapped, in the light theme at 640 × 340.
    pub fn new(kind: ChartKind) -> Self {
        Self {
            schema_version: CHART_VERSION,
            kind,
            x: None,
            y: None,
            z: None,
            group: None,
            columns: Vec::new(),
            bins: default_bins(),
            stacked: false,
            title: None,
            theme: ThemeName::default(),
            style: PlotStyle::default(),
            palette: Vec::new(),
            width: default_width(),
            height: default_height(),
        }
    }

    /// The measure, or why the chart cannot be drawn without one.
    pub(crate) fn need_y(&self, table: &Table) -> PlotResult<&str> {
        need(table, self.y.as_deref(), "choose a measure (y)")
    }

    pub(crate) fn need_x(&self, table: &Table) -> PlotResult<&str> {
        need(table, self.x.as_deref(), "choose a second measure (x)")
    }

    pub(crate) fn need_group(&self, table: &Table) -> PlotResult<&str> {
        need(table, self.group.as_deref(), "choose the groups")
    }
}

/// `column`, when it is one of `table`'s.
pub(crate) fn need<'a>(table: &Table, column: Option<&'a str>, missing: &str) -> PlotResult<&'a str> {
    let c = column.ok_or_else(|| PlotError::Figure(missing.into()))?;
    if table.has(c) { Ok(c) } else { Err(PlotError::Figure(format!("{c} is not a column of this table"))) }
}

/// `chart` drawn from `table`.
pub fn render(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    use ChartKind as K;
    if chart.schema_version > CHART_VERSION {
        return Err(PlotError::Figure(format!(
            "chart version {} is newer than this garnish reads ({CHART_VERSION})",
            chart.schema_version
        )));
    }
    match chart.kind {
        K::Density | K::Ridgeline => distribution::density(chart, table),
        K::Qq => distribution::qq(chart, table),
        K::Heatmap | K::Correlogram => matrix::correlation(chart, table),
        K::Density2d => matrix::density_2d(chart, table),
        K::Lollipop => ranking::lollipop(chart, table),
        K::CircularBar => ranking::circular_bar(chart, table),
        K::Radar => ranking::radar(chart, table),
        K::Parallel => ranking::parallel(chart, table),
        K::GroupedStackedBar => ranking::grouped_bars(chart, table),
        K::Wordcloud => ranking::wordcloud(chart, table),
        K::Pie | K::Doughnut => whole::pie(chart, table),
        K::Treemap => whole::treemap(chart, table),
        K::Waffle => whole::waffle(chart, table),
        K::CircularPacking => whole::packing(chart, table),
        K::Area | K::StackedArea | K::Streamchart => evolution::area(chart, table),
        K::Dendrogram => hierarchy::dendrogram(chart, table),
        K::Sankey => flow::sankey(chart, table),
        K::Chord | K::Arc | K::Network | K::EdgeBundling => flow::graph(chart, table),
        K::Scatter3d => projection::scatter_3d(chart, table),
    }
}

/// `chart` drawn from `table` as SVG, the chart's spec kept in the SVG's metadata.
pub fn render_svg(chart: &Chart, table: &Table) -> PlotResult<String> {
    let scene = render(chart, table)?;
    let spec = serde_json::to_string(chart).map_err(|e| PlotError::Figure(e.to_string()))?;
    Ok(crate::svg::to_svg(&scene, Some(&spec)))
}

#[cfg(test)]
mod tests;
