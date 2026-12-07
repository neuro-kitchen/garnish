//! garnish plot: figures as a grammar of graphics (ggplot's idioms) over tables, drawing the
//! analysis' own statistics, rendered in pure Rust.
//!
//! - [`build`]: each layer's stat and position, giving marks; any layer's data as a table.
//! - [`layout`]: computed layers to a [`scene::Scene`] of shapes in pixels, in a [`theme`].
//! - [`scale`]: data to pixels (linear, log10, bands) and nice ticks.
//! - [`svg`]: scenes as SVG, the figure's spec kept inside; [`render_svg`] does it all.
//! - [`export`]: SVG to PDF and PNG (features `pdf`, `png`), by a path's extension.
//! - [`gallery`]: plots that are not layers of the grammar (density, Q–Q, correlation matrices,
//!   treemap, sankey, …) from a [`Chart`], in the same theme, style and palette.
//! - [`drawing`]: either of the two from one JSON spec ([`Drawing`]), drawn the same way.
//! - [`catalog`]: every plot declared once (family, inputs by role, grammar or gallery).
//! - [`color`]: colour science for palettes (Lab, ΔE, colour-vision simulation, harmonies).
//! - [`annotate`]: significance brackets from `garnish-ops`' pairwise comparisons.
//! - [`kde`]: kernel density estimates (Silverman's bandwidth) for violins and density curves.
//! - [`spec`]: the figure as data (aesthetics, layers of geoms, stats and positions, scales,
//!   labels, theme); [`builder`]: the same in ggplot's idioms (`figure() + geom_point()`).
//!
//! Every type of a figure or chart is plain serde data with a JSON Schema (schemars): the CLI,
//! Python and a `pipeline.json` carry the same specs the app draws.

pub mod annotate;
pub mod build;
pub mod builder;
pub mod catalog;
pub mod color;
pub mod drawing;
mod error;
pub mod export;
pub mod gallery;
pub mod kde;
pub mod layout;
pub mod scale;
pub mod scene;
pub mod spec;
pub mod svg;
pub mod theme;

pub use annotate::{BracketLabel, significance_brackets};
pub use build::{Built, build};
pub use catalog::{Family, PlotKind};
pub use drawing::Drawing;
pub use error::{PlotError, PlotResult};
pub use gallery::{CHART_VERSION, Chart, ChartKind};
pub use spec::{
    Aes, Bracket, FIGURE_VERSION, Facet, Figure, Geom, Interval, Layer, LegendPosition, NumberFormat, PlotStyle,
    Position, Stat, Style, ThemeName, TickDirection,
};

/// `figure` drawn from `table` as SVG, its spec kept in the SVG's metadata.
pub fn render_svg(figure: &Figure, table: &garnish_core::Table) -> PlotResult<String> {
    let built = build(figure, table)?;
    let scene = layout::layout(&built, figure);
    let spec = serde_json::to_string(figure).map_err(|e| PlotError::Figure(e.to_string()))?;
    Ok(svg::to_svg(&scene, Some(&spec)))
}
