//! garnish plot: figures as a grammar of graphics (ggplot's idioms) over tables, drawing the
//! analysis' own statistics, rendered in pure Rust.
//!
//! - [`build`]: each layer's stat and position, giving marks; any layer's data as a table.
//! - [`layout`]: computed layers to a [`scene::Scene`] of shapes in pixels, in a [`theme`].
//! - [`scale`]: data to pixels (linear, log10, bands) and nice ticks.
//! - [`svg`]: scenes as SVG, the figure's spec kept inside; [`render_svg`] does it all.
//! - [`export`]: SVG to PDF and PNG (features `pdf`, `png`), by a path's extension.
//! - [`spec`]: the figure as data (aesthetics, layers of geoms, stats and positions, scales,
//!   labels, theme); [`builder`]: the same in ggplot's idioms (`figure() + geom_point()`).
//!
//! The domain is built on the layers below (core, library, engine) and reaches the front ends only
//! through registration points, never by them naming its types:
//!
//! | Front end | Registration point | Here |
//! |---|---|---|
//! | formats (every front end) | `garnish_io::Formats::register_first` | [`register_formats`] |
//! | pipelines (every front end) | `garnish_pipeline::run::Registry::register` | [`register_ops`] |
//! | the app | `garnish_app_core::AppPlugin` | `plugins/app/garnish-app-plot` |
//! | Python | a submodule of the one extension | `bindings/python/garnish-py-plot` |
//!
//! Domain types that grew into `garnish-core` in earlier projects (recordings and time in
//! dsp-kitchen) belong here.

pub mod build;
pub mod builder;
mod error;
pub mod export;
pub mod layout;
pub mod scale;
pub mod scene;
pub mod spec;
pub mod svg;
pub mod theme;

pub use build::{Built, build};
pub use error::{PlotError, PlotResult};
pub use spec::{Aes, Figure, Geom, Interval, Layer, Position, Stat, ThemeName};

use garnish_io::Formats;

/// Adds the domain's file formats, before the generic ones (they are more specific).
pub fn register_formats(_formats: &mut Formats) {
    // formats.register_first(Box::new(MyFormat));
}

/// Adds the domain's pipeline operations.
#[cfg(feature = "run")]
pub fn register_ops(_registry: &mut garnish_pipeline::run::Registry) {
    // registry.register("my_op", run_my_op);
}

/// `figure` drawn from `table` as SVG, its spec kept in the SVG's metadata.
pub fn render_svg(figure: &Figure, table: &garnish_core::Table) -> PlotResult<String> {
    let built = build(figure, table)?;
    let scene = layout::layout(&built, figure);
    let spec = serde_json::to_string(figure).map_err(|e| PlotError::Figure(e.to_string()))?;
    Ok(svg::to_svg(&scene, Some(&spec)))
}
