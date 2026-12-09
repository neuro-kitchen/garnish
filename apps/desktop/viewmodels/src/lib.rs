//! Headless-testable MVVM view-models for garnish (kitchen decision 0010).
//!
//! View-models own screen state, loaded tables, statistical analyses, figure builders, pipelines,
//! and script-op files—with zero GPUI dependency so everything can be tested headlessly.

/// The example tables (garnish-service's).
pub use garnish_service::examples as datasets;
pub mod analysis;
mod app;
pub mod calls;
/// The Console's tables: the desktop's (mapped files); none in a browser.
#[cfg(not(target_family = "wasm"))]
mod console;
#[cfg(target_family = "wasm")]
#[path = "console_web.rs"]
mod console;
pub mod device;
mod examples;
pub mod jobs;
pub mod plugin;
mod quick;
mod table;
pub mod views;

use std::path::Path;
use std::sync::Arc;

use garnish_core::compute::ComputeTarget;
use kitchen_client::Runtime;

pub use garnish_core::{ArithOp, CurationOpKind, CurationStep, CurationStepReport, FilterCmp};
/// How garnish reads scripts (`@garnish.op`).
pub use garnish_data::script_options;
/// The ops' catalog, input roles and guide.
pub use garnish_pipeline as operations;
/// The session document (`session.json`): views, analyses, palettes.
pub use garnish_session as session;
/// The runtime the screens ask (rows on screen, off the UI thread).
pub use kitchen_client;
/// Colour science for the palette editor (Lab, ΔE, colour-vision simulation, harmonies).
pub use lienzo::color;

pub use app::{
    AnalysisEntry, AppViewModel, OpenedSession, PipelineFigure, RawCheck, SavedFigure, SessionJob, SystemInfo,
};
pub use calls::{CallJob, RowsPage, Then, table_rows};
pub use console::ConsoleTables;
pub use examples::ExampleKind;
pub use quick::{PipelineStep, QuickPlot, StatOp, op_title};
pub use table::{ColumnSummary, LoadedTable, TableGrid, role_label};

/// Factory closure provided by `garnish-app` to hot-rebuild the runtime when the user changes
/// compute backend in Settings → Compute (keeps `garnish-app-viewmodels` free of `garnish-runtime`).
pub type RuntimeFactory = Arc<dyn Fn(&Path, ComputeTarget) -> Result<Arc<dyn Runtime>, String> + Send + Sync>;

/// The top-level workspaces of the garnish application (`knowledge/app-design/apps.md`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Data,
    Statistics,
    Figures,
    Analyses,
    Pipeline,
    Code,
}

impl Screen {
    pub const ALL: [Screen; 6] =
        [Screen::Data, Screen::Statistics, Screen::Figures, Screen::Analyses, Screen::Pipeline, Screen::Code];

    pub fn title(self) -> &'static str {
        match self {
            Screen::Data => "Data",
            Screen::Statistics => "Statistics",
            Screen::Figures => "Figures",
            Screen::Analyses => "Analyses",
            Screen::Pipeline => "Pipeline",
            Screen::Code => "Code",
        }
    }
}

#[cfg(test)]
mod tests;
