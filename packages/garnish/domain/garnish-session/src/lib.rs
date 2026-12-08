//! The session document (`session.json`): what a person built in the app (the table, the plots,
//! the analyses, the palette), saved as plain serde data that any front end reads.
//!
//! | File | What |
//! |---|---|
//! | [`doc`] | [`SessionDoc`], its version, reading (with [`migrate`]) and writing |
//! | [`view`] | [`ViewDoc`]: one plot, its mapping, steps, test and look |
//! | [`analysis`] | [`AnalysisDoc`]: one statistical analysis, its inputs by role |
//! | [`draw`] | a view's steps run and its plot made: a grammar figure or a gallery chart |
//! | [`figure`] | [`FigureDoc`]: one saved figure |
//! | [`compile`] | the session as a `kitchen_contract::Pipeline` (`pipeline.json`) |
//! | [`palette`] | named palettes: built in, and saved in `.garnish/palettes/` |
//! | [`report`] | the text, Python and command line that reproduce an analysis |
//! | [`migrate`] | older session versions brought to this one |
//!
//! The plots it names are `garnish-pipeline`'s [`PlotKind`]s, the ops `garnish-pipeline`' ids.

pub mod analysis;
pub mod compile;
pub mod doc;
pub mod draw;
pub mod figure;
pub mod migrate;
pub mod palette;
pub mod report;
pub mod view;

#[cfg(test)]
mod tests;

pub use analysis::AnalysisDoc;
pub use doc::{SESSION_VERSION, SessionDoc};
pub use draw::view_table;
pub use figure::{FigureDoc, FigureSettings};
pub use garnish_core::input::{ColumnKind, InputRole};
pub use garnish_pipeline::{Family, PlotKind};
pub use lienzo::{BracketLabel, Drawing};
pub use palette::{PaletteKind, PaletteSpec, builtin_palettes, load_custom_palettes, save_custom_palette};
pub use report::{PaperReport, build_paper_report};
pub use view::ViewDoc;
