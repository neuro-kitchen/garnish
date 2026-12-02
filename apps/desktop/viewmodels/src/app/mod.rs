//! The app's view-model: its state ([`AppViewModel`]) and its commands, one file per concern.
//!
//! | File | What |
//! |---|---|
//! | `workspace.rs` | scripts, offers, opening tables |
//! | `curation.rs` | curation steps, column roles |
//! | `figures.rs` | the quick plot and saved figures |
//! | `sessions.rs` | saving and opening a session, its figures with it |
//! | `runtime.rs` | the compute device, running ops |
//! | `pipeline_figures.rs` | a pipeline's Figure node edited as a view |
//! | `palettes_views.rs` | palettes and Statistics views |

mod curation;
mod figures;
mod runtime;
mod sessions;
mod palettes_views;
mod pipeline_figures;
mod workspace;

pub use pipeline_figures::PipelineFigure;
pub use sessions::{OpenedSession, SessionJob};
pub use workspace::RawCheck;

use std::path::PathBuf;
use std::sync::Arc;

use garnish_core::{CurationStep, CurationStepReport};
use garnish_plot::scene::Scene;
use garnish_plot::{Drawing, Figure, ThemeName};
use kitchen_client::{Caller, Runtime, SourceEntry};
use kitchen_contract::{OpSpec, RunRecord};

use crate::{device, session, views};
use crate::{Screen, ExampleKind, QuickPlot, StatOp, PipelineStep, TableGrid, LoadedTable, RuntimeFactory};

/// One completed statistical analysis entry shown in Statistics and Analyses.
#[derive(Debug, Clone)]
pub struct AnalysisEntry {
    pub title: String,
    pub table_name: String,
    pub headline: String,
    pub grid: Option<TableGrid>,
}

/// Runtime system diagnostics displayed on the homepage's "This computer" card.
#[derive(Debug, Clone)]
pub struct SystemInfo {
    pub drawing: String,
    pub threads: usize,
    pub compute: String,
}

impl SystemInfo {
    pub fn detect(compute_label: impl Into<String>) -> Self {
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
        Self { drawing: "GPUI (hardware accelerated)".into(), threads, compute: compute_label.into() }
    }
}

/// One generated figure kept in the Figures gallery (previewed on the left, added to the
/// visualization container on the right).
#[derive(Debug, Clone)]
pub struct SavedFigure {
    pub id: usize,
    pub title: String,
    pub subtitle: String,
    pub theme: ThemeName,
    /// Its plot: a figure of the grammar or a gallery chart.
    pub drawing: Drawing,
    /// The runtime's table it draws (its view's step columns included), so it redraws on its own.
    pub table: String,
    pub scene: Scene,
    /// The Statistics view it was made from (its summary is that view's result).
    pub view_id: Option<usize>,
    /// That view as it was then (its steps make the columns drawn).
    pub view: Option<session::ViewDoc>,
}

/// Root ViewModel for a garnish workspace window.
pub struct AppViewModel {
    pub(crate) runtime: Arc<dyn Runtime>,
    pub(crate) runtime_factory: Option<RuntimeFactory>,
    pub(crate) caller: Caller,
    pub workspace: PathBuf,
    pub screen: Screen,
    pub compute: device::ComputeState,
    pub system: SystemInfo,
    pub sources: Vec<SourceEntry>,
    pub opened_paths: Vec<PathBuf>,
    /// Untouched source table as loaded from disk or bundled examples.
    pub raw_table: Option<LoadedTable>,
    /// Active table (curated non-destructively from `raw_table` via `curation_steps`).
    pub active_table: Option<LoadedTable>,
    /// Ordered non-destructive curation steps applied in Explore.
    pub curation_steps: Vec<CurationStep>,
    /// Row/column delta report per curation step.
    pub curation_reports: Vec<CurationStepReport>,
    /// Column names created by curation steps (`mutate`, `zscore`, etc.).
    pub derived_columns: Vec<String>,
    pub(crate) next_curation_id: u64,
    pub active_example: Option<ExampleKind>,
    pub selected_value_col: Option<String>,
    pub selected_group_col: Option<String>,
    pub ops: Vec<OpSpec>,
    pub plot_kind: QuickPlot,
    pub active_figure: Option<Figure>,
    pub active_scene: Option<Scene>,
    pub active_theme: ThemeName,
    pub figures: Vec<SavedFigure>,
    pub pinned_figures: Vec<usize>,
    /// The saved figure last opened on the artboard: the one exported.
    pub shown_figure: Option<usize>,
    pub(crate) next_figure_id: usize,
    pub palettes: Vec<session::PaletteSpec>,
    pub session: session::SessionDoc,
    /// Where the session was last saved or opened.
    pub session_path: Option<PathBuf>,
    /// Changes when another session opens: what a screen keeps of the old one goes.
    pub session_generation: u64,
    pub selected_stat_view: usize,
    /// Tables code handed over in the Console, and those they replaced.
    pub console_made: Vec<LoadedTable>,
    /// The table being opened (its ticket: a later one replaces it).
    pub(crate) opening: Option<u64>,
    /// The change of the raw file already told (the file's state then, as JSON).
    pub(crate) raw_changed: Option<(u64, serde_json::Value)>,
    /// Calls to the runtime the views run off the UI thread (`calls.rs`).
    pub(crate) calls: Vec<crate::calls::CallJob>,
    /// Values a filter starts with, by column of the active table.
    pub(crate) samples: std::collections::HashMap<String, Vec<String>>,
    /// Changes with the quick plot's settings: its scene and checks drawn for an older one go.
    pub(crate) quick_stamp: u64,
    /// The checks of the chosen measure and groups, as the runtime last answered.
    pub(crate) data_checks: Vec<garnish_operations::guide::DataCheckItem>,
    /// Changes with Explore's steps: a curated table opened for older steps goes.
    pub(crate) curation_generation: u64,
    /// The pipeline's Figure node being edited.
    pub(crate) pipeline_figure: Option<PipelineFigure>,
    /// The selected Statistics view (by id).
    pub selected_view_id: usize,
    /// The selected analysis (by id).
    pub selected_analysis_id: usize,
    pub(crate) next_analysis_id: usize,
    /// Each analysis's last result.
    pub(crate) analysis_results: std::collections::HashMap<usize, Result<AnalysisEntry, String>>,
    pub(crate) next_stat_view_id: usize,
    /// Each view's plot, checks and columns, drawn off the UI thread.
    pub(crate) view_outputs: std::collections::HashMap<usize, views::ViewOutput>,
    /// Each view's last test result.
    pub(crate) view_results: std::collections::HashMap<usize, Result<AnalysisEntry, String>>,
    /// The stamp each output was drawn for, and those being drawn.
    pub(crate) view_stamps: std::collections::HashMap<usize, u64>,
    pub(crate) view_pending: std::collections::HashMap<usize, u64>,
    pub example_previews: Vec<(ExampleKind, Scene)>,
    pub pipeline: Vec<PipelineStep>,
    pub selected_step: Option<usize>,
    pub(crate) next_step_id: usize,
    pub analyses: Vec<AnalysisEntry>,
    pub runs: Vec<RunRecord>,
    pub status: String,
    pub error: Option<String>,
}

impl AppViewModel {
    pub fn new(runtime: Arc<dyn Runtime>, workspace: PathBuf, compute_label: impl Into<String>) -> Self {
        let compute = device::probe_compute(None);
        let label_str: String = compute_label.into();
        let display_compute = if label_str.is_empty() { compute.label.clone() } else { label_str };
        let mut palettes = session::builtin_palettes();
        palettes.extend(session::load_custom_palettes(&workspace));
        let example_previews = ExampleKind::ALL.into_iter().map(|kind| (kind, kind.preview_glyph())).collect();
        let mut vm = Self {
            runtime,
            runtime_factory: None,
            caller: Caller::new("local", "garnish-app"),
            workspace,
            screen: Screen::Data,
            compute,
            system: SystemInfo::detect(display_compute),
            sources: Vec::new(),
            opened_paths: Vec::new(),
            raw_table: None,
            active_table: None,
            curation_steps: Vec::new(),
            curation_reports: Vec::new(),
            derived_columns: Vec::new(),
            next_curation_id: 1,
            active_example: None,
            selected_value_col: None,
            selected_group_col: None,
            ops: Vec::new(),
            plot_kind: QuickPlot::Boxplot,
            active_figure: None,
            active_scene: None,
            active_theme: ThemeName::Nature,
            figures: Vec::new(),
            pinned_figures: Vec::new(),
            shown_figure: None,
            next_figure_id: 1,
            palettes,
            session: session::SessionDoc::default(),
            session_path: None,
            session_generation: 0,
            selected_stat_view: 0,
            console_made: Vec::new(),
            opening: None,
            raw_changed: None,
            calls: Vec::new(),
            samples: Default::default(),
            quick_stamp: 0,
            data_checks: Vec::new(),
            curation_generation: 0,
            pipeline_figure: None,
            selected_view_id: 0,
            selected_analysis_id: 0,
            next_analysis_id: 1,
            analysis_results: Default::default(),
            view_outputs: Default::default(),
            view_results: Default::default(),
            view_stamps: Default::default(),
            view_pending: Default::default(),
            next_stat_view_id: 1,
            example_previews,
            pipeline: vec![
                PipelineStep { id: 1, op: StatOp::Describe, last_headline: None },
                PipelineStep { id: 2, op: StatOp::OneWayAnova, last_headline: None },
                PipelineStep { id: 3, op: StatOp::TukeyHsd, last_headline: None },
            ],
            selected_step: Some(0),
            next_step_id: 4,
            analyses: Vec::new(),
            runs: Vec::new(),
            status: "Ready".into(),
            error: None,
        };
        let _ = vm.refresh();
        vm
    }

    /// Attaches a runtime factory so Settings → Compute can hot-switch compute targets.
    pub fn with_runtime_factory(mut self, factory: RuntimeFactory) -> Self {
        self.runtime_factory = Some(factory);
        self
    }
}
