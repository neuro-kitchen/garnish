//! Headless-testable MVVM view-models for garnish (kitchen decision 0010).
//!
//! View-models own screen state, loaded tables, statistical analyses, figure builders, pipelines,
//! and script-op files—with zero GPUI dependency so everything can be tested headlessly.

pub mod datasets;
pub mod device;
pub mod gallery_plots;
pub mod jobs;
pub mod session;
pub mod views;
pub mod analysis;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use garnish_core::compute::ComputeTarget;
/// The ops' catalog, input roles and guide.
pub use garnish_operations as operations;
pub use garnish_core::{ArithOp, CurationOpKind, CurationStep, CurationStepReport, FilterCmp};
use garnish_core::{Role, Table};
use garnish_model::PortType;
use garnish_plot::builder::{aes, figure, geom_bar, geom_boxplot, geom_line, geom_point, geom_violin, jitter};
use garnish_plot::scene::{Scene, Shape};
use garnish_plot::{Figure, ThemeName};
use kitchen_client::{Caller, OpsFilter, Runtime, RuntimeError, Source, SourceEntry, Target};
use kitchen_contract::{Format, OpSpec, ParamValue, RunRecord, Type};

/// Factory closure provided by `garnish-app` to hot-rebuild the runtime when the user changes
/// compute backend in Settings → Compute (keeps `garnish-viewmodels` free of `garnish-runtime`).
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

/// Bundled classic scientific benchmark datasets shown on the Data homepage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExampleKind {
    Iris,
    ToothGrowth,
    StudentSleep,
}

impl ExampleKind {
    pub const ALL: [ExampleKind; 3] = [ExampleKind::Iris, ExampleKind::ToothGrowth, ExampleKind::StudentSleep];

    pub fn title(self) -> &'static str {
        match self {
            Self::Iris => "Fisher's Iris",
            Self::ToothGrowth => "ToothGrowth",
            Self::StudentSleep => "Student's Sleep",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::Iris => "150 rows · sepal & petal · 3 species",
            Self::ToothGrowth => "60 rows · 2 supplements · 3 doses",
            Self::StudentSleep => "20 rows · 10 patients · paired t",
        }
    }

    /// Generates the real in-memory [`Table`] for this benchmark dataset.
    pub fn build_table(self) -> Option<Table> {
        match self {
            Self::Iris => datasets::iris_table(),
            Self::ToothGrowth => datasets::tooth_growth_table(),
            Self::StudentSleep => datasets::student_sleep_table(),
        }
    }

    /// Clean, minimalist Okabe–Ito vector glyph for the homepage cards (no axis chrome).
    pub fn preview_glyph(self) -> Scene {
        let mut shapes = Vec::new();
        match self {
            Self::Iris => {
                // Three Okabe-Ito clusters/boxplots (setosa, versicolor, virginica)
                let specs = [
                    (46.0, 56.0, 80.0, 68.0, 42.0, 92.0, "#0072b2"),
                    (116.0, 36.0, 62.0, 48.0, 22.0, 74.0, "#e69f00"),
                    (186.0, 20.0, 48.0, 34.0, 10.0, 60.0, "#009e73"),
                ];
                for (cx, top, bot, med, w_top, w_bot, col) in specs {
                    let c = col.to_string();
                    shapes.push(Shape::Line {
                        points: vec![(cx, w_top), (cx, top)],
                        stroke: c.clone(),
                        width: 1.5,
                        opacity: 1.0,
                    });
                    shapes.push(Shape::Line {
                        points: vec![(cx, bot), (cx, w_bot)],
                        stroke: c.clone(),
                        width: 1.5,
                        opacity: 1.0,
                    });
                    shapes.push(Shape::Rect {
                        x: cx - 16.0,
                        y: top,
                        width: 32.0,
                        height: bot - top,
                        fill: "none".into(),
                        opacity: 0.0,
                        stroke: Some((c.clone(), 1.8)),
                    });
                    shapes.push(Shape::Line {
                        points: vec![(cx - 16.0, med), (cx + 16.0, med)],
                        stroke: c,
                        width: 2.0,
                        opacity: 1.0,
                    });
                }
            }
            Self::ToothGrowth => {
                // Two dose-response curves (OJ & VC across 0.5, 1.0, 2.0 mg)
                let oj = vec![(44.0, 68.0), (120.0, 36.0), (196.0, 22.0)];
                let vc = vec![(44.0, 86.0), (120.0, 54.0), (196.0, 24.0)];
                shapes.push(Shape::Line { points: oj.clone(), stroke: "#e69f00".into(), width: 2.2, opacity: 1.0 });
                shapes.push(Shape::Line { points: vc.clone(), stroke: "#0072b2".into(), width: 2.2, opacity: 1.0 });
                for &(x, y) in &oj {
                    shapes.push(Shape::Circle { cx: x, cy: y, r: 4.0, fill: "#e69f00".into(), opacity: 1.0 });
                }
                for &(x, y) in &vc {
                    shapes.push(Shape::Circle { cx: x, cy: y, r: 4.0, fill: "#0072b2".into(), opacity: 1.0 });
                }
            }
            Self::StudentSleep => {
                // Paired slopegraph lines (Drug 1 -> Drug 2)
                let pairs =
                    [(78.0, 58.0), (70.0, 48.0), (62.0, 42.0), (54.0, 34.0), (46.0, 28.0), (84.0, 66.0), (38.0, 22.0)];
                for (y0, y1) in pairs {
                    shapes.push(Shape::Line {
                        points: vec![(54.0, y0), (186.0, y1)],
                        stroke: "#88919c".into(),
                        width: 1.2,
                        opacity: 0.75,
                    });
                    shapes.push(Shape::Circle { cx: 54.0, cy: y0, r: 3.5, fill: "#0072b2".into(), opacity: 1.0 });
                    shapes.push(Shape::Circle { cx: 186.0, cy: y1, r: 3.5, fill: "#e69f00".into(), opacity: 1.0 });
                }
            }
        }
        Scene { width: 240.0, height: 104.0, background: "none".into(), font_family: "IBM Plex Sans".into(), shapes }
    }
}

/// Interactive plot geometry choice in the Figures workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlotKind {
    Boxplot,
    Violin,
    Points,
    Line,
    Bar,
}

impl PlotKind {
    pub const ALL: [PlotKind; 5] =
        [PlotKind::Boxplot, PlotKind::Violin, PlotKind::Points, PlotKind::Line, PlotKind::Bar];

    pub fn label(self) -> &'static str {
        match self {
            Self::Boxplot => "Boxplot",
            Self::Violin => "Violin",
            Self::Points => "Scatter",
            Self::Line => "Line",
            Self::Bar => "Bar",
        }
    }
}

/// Statistical operations runnable directly from Statistics and Pipeline workspaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatOp {
    WelchAnova,
    PairwiseWelch,
    OneWayAnova,
    KruskalWallis,
    TukeyHsd,
    ShapiroWilk,
    Describe,
}

impl StatOp {
    pub const ALL: [StatOp; 7] = [
        StatOp::WelchAnova,
        StatOp::PairwiseWelch,
        StatOp::OneWayAnova,
        StatOp::KruskalWallis,
        StatOp::TukeyHsd,
        StatOp::ShapiroWilk,
        StatOp::Describe,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::WelchAnova => "Welch's ANOVA",
            Self::PairwiseWelch => "Pairwise Welch t",
            Self::OneWayAnova => "One-way ANOVA",
            Self::KruskalWallis => "Kruskal–Wallis",
            Self::TukeyHsd => "Tukey HSD",
            Self::ShapiroWilk => "Shapiro–Wilk",
            Self::Describe => "Describe",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::WelchAnova => "Welch's heteroscedastic one-way ANOVA (unequal variances).",
            Self::PairwiseWelch => "Pairwise Welch's t-tests with Holm adjustment.",
            Self::OneWayAnova => "One-way analysis of variance (F-statistic and p-value).",
            Self::KruskalWallis => "Non-parametric rank-based comparison across groups.",
            Self::TukeyHsd => "Tukey honestly significant difference post-hoc comparisons.",
            Self::ShapiroWilk => "Test of normality on the selected numeric column.",
            Self::Describe => "Count, mean, SD, median, IQR, min and max per group.",
        }
    }
}

/// One step in the interactive Pipeline workspace.
#[derive(Debug, Clone)]
pub struct PipelineStep {
    pub id: usize,
    pub op: StatOp,
    pub last_headline: Option<String>,
}

/// Summary of one column in the active table.
#[derive(Debug, Clone)]
pub struct ColumnSummary {
    pub name: String,
    pub is_numeric: bool,
    pub role: Role,
    pub unit: Option<String>,
}

/// A column's values for a view: numbers, or text (`None`: missing).
#[derive(Debug, Clone, PartialEq)]
pub enum ColumnValues {
    Numbers(Vec<Option<f64>>),
    Labels(Vec<Option<String>>),
}

/// An op's name for people ("Welch's ANOVA"), or its id when it is not garnish's.
pub fn op_title(id: &str) -> String {
    garnish_operations::defs().into_iter().find(|d| d.spec.id == id).map(|d| d.spec.title).unwrap_or_else(|| id.to_string())
}

/// The console cell's input: the table to hand it.
pub struct ConsoleInput {
    dir: PathBuf,
    table: Table,
    name: String,
}

impl ConsoleInput {
    /// Writes the table as Parquet (blocking): the cell's folder and its input
    /// (`{"table": path, "name": …, "columns": […]}`).
    pub fn prepare(self) -> Result<(PathBuf, serde_json::Value), String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let path = self.dir.join("table.parquet");
        garnish_io::write_table(&self.table, &path).map_err(|e| format!("{}: {e}", path.display()))?;
        let cols = self.table.names();
        Ok((self.dir, serde_json::json!({"table": path.display().to_string(), "name": self.name, "columns": cols})))
    }
}

/// A role's word on a column's tag.
pub fn role_label(role: Role) -> &'static str {
    match role {
        Role::Measure => "Measure",
        Role::Group => "Group",
        Role::Id => "Id",
        Role::Other => "Other",
    }
}

/// Formatted tabular grid ready for GPUI rendering (headers + stringified rows).
#[derive(Debug, Clone)]
pub struct TableGrid {
    pub headers: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub total_rows: usize,
}

impl TableGrid {
    pub fn from_table(table: &Table, max_rows: usize) -> Self {
        let headers = table.names();
        let total_rows = table.height();
        let take = total_rows.min(max_rows);
        let cols_data: Vec<Vec<String>> = headers
            .iter()
            .map(|name| {
                if let Ok(vals) = table.values(name) {
                    vals.into_iter()
                        .take(take)
                        .map(|v| match v {
                            Some(x) if x.is_finite() => format_num(x),
                            Some(_) => "NaN".into(),
                            None => "—".into(),
                        })
                        .collect()
                } else if let Ok(labels) = table.labels(name) {
                    labels.into_iter().take(take).collect()
                } else {
                    vec!["—".into(); take]
                }
            })
            .collect();

        let mut rows = Vec::with_capacity(take);
        for r in 0..take {
            rows.push(cols_data.iter().map(|c| c.get(r).cloned().unwrap_or_default()).collect());
        }
        Self { headers, rows, total_rows }
    }
}

fn format_num(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let abs = x.abs();
    if abs >= 1e5 || abs < 1e-3 {
        format!("{x:.3e}")
    } else if (x - x.round()).abs() < 1e-9 {
        format!("{:.0}", x)
    } else {
        format!("{x:.3}")
    }
}

/// An open table in the Data workspace.
#[derive(Debug, Clone)]
pub struct LoadedTable {
    /// Unique per table read (a view keeps what it built from it until this changes).
    pub id: u64,
    pub name: String,
    pub path: Option<PathBuf>,
    pub is_example: bool,
    pub table: Table,
    pub columns: Vec<ColumnSummary>,
    pub preview: TableGrid,
}

impl LoadedTable {
    pub fn from_table(name: String, path: Option<PathBuf>, is_example: bool, table: Table) -> Self {
        let columns = table
            .names()
            .into_iter()
            .map(|col| {
                let is_numeric = table.is_numeric(&col);
                let meta = table.meta(&col);
                ColumnSummary { name: col, is_numeric, role: meta.role, unit: meta.unit }
            })
            .collect();
        let preview = TableGrid::from_table(&table, 150);
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let id = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        Self { id, name, path, is_example, table, columns, preview }
    }

    /// Every column's values, for a table view: numbers for number columns, text for the rest
    /// (blocking: run it off the UI thread for a large table).
    pub fn column_values(&self) -> Vec<(String, Option<String>, ColumnValues)> {
        self.columns
            .iter()
            .map(|c| {
                let values = if c.is_numeric {
                    ColumnValues::Numbers(self.table.values(&c.name).unwrap_or_default())
                } else {
                    ColumnValues::Labels(
                        self.table
                            .labels(&c.name)
                            .unwrap_or_default()
                            .into_iter()
                            .map(|s| (!s.is_empty()).then_some(s))
                            .collect(),
                    )
                };
                (c.name.clone(), c.unit.clone(), values)
            })
            .collect()
    }

    pub fn refresh_columns(&mut self) {
        for c in &mut self.columns {
            let meta = self.table.meta(&c.name);
            c.role = meta.role;
            c.unit = meta.unit;
        }
    }
}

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
    pub plot_kind: PlotKind,
    pub theme: ThemeName,
    pub figure: Figure,
    pub scene: Scene,
    /// The Statistics view it was made from (its summary is that view's result).
    pub view_id: Option<usize>,
}

/// Root ViewModel for a garnish workspace window.
pub struct AppViewModel {
    runtime: Arc<dyn Runtime>,
    runtime_factory: Option<RuntimeFactory>,
    caller: Caller,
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
    /// Ordered non-destructive Polars curation steps applied in Explore.
    pub curation_steps: Vec<CurationStep>,
    /// Row/column delta report per curation step.
    pub curation_reports: Vec<CurationStepReport>,
    /// Column names created by curation steps (`mutate`, `zscore`, etc.).
    pub derived_columns: Vec<String>,
    next_curation_id: u64,
    pub active_example: Option<ExampleKind>,
    pub selected_value_col: Option<String>,
    pub selected_group_col: Option<String>,
    pub ops: Vec<OpSpec>,
    pub plot_kind: PlotKind,
    pub active_figure: Option<Figure>,
    pub active_scene: Option<Scene>,
    pub active_theme: ThemeName,
    pub figures: Vec<SavedFigure>,
    pub pinned_figures: Vec<usize>,
    next_figure_id: usize,
    pub palettes: Vec<session::PaletteSpec>,
    pub session: session::SessionDoc,
    pub selected_stat_view: usize,
    /// The selected Statistics view (by id).
    pub selected_view_id: usize,
    /// The selected analysis (by id).
    pub selected_analysis_id: usize,
    next_analysis_id: usize,
    /// Each analysis's last result.
    pub(crate) analysis_results: std::collections::HashMap<usize, Result<AnalysisEntry, String>>,
    next_stat_view_id: usize,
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
    next_step_id: usize,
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
            plot_kind: PlotKind::Boxplot,
            active_figure: None,
            active_scene: None,
            active_theme: ThemeName::Nature,
            figures: Vec::new(),
            pinned_figures: Vec::new(),
            next_figure_id: 1,
            palettes,
            session: session::SessionDoc::default(),
            selected_stat_view: 0,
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

    /// Directory where user `@garnish.op` Python scripts live.
    pub fn ops_dir(&self) -> PathBuf {
        self.workspace.join(".garnish").join("ops")
    }

    /// Lists `.py` script files in `.garnish/ops/`.
    pub fn list_scripts(&self) -> Vec<PathBuf> {
        let dir = self.ops_dir();
        let Ok(rd) = std::fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut out: Vec<PathBuf> =
            rd.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "py")).collect();
        out.sort();
        out
    }

    /// Saves a script into `.garnish/ops/<filename>` and refreshes runtime ops.
    pub fn save_script(&mut self, filename: &str, contents: &str) -> Result<PathBuf, String> {
        let dir = self.ops_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(filename);
        std::fs::write(&path, contents).map_err(|e| e.to_string())?;
        self.status = format!("Saved {}", path.display());
        let _ = self.refresh();
        Ok(path)
    }

    /// Context types currently offered by the active screen.
    pub fn offers(&self) -> Vec<Type> {
        let mut out = Vec::new();
        if self.active_table.is_some() {
            out.push(PortType::Table.contract());
        }
        if self.active_figure.is_some() {
            out.push(PortType::Figure.contract());
        }
        out
    }

    /// Refreshes available ops from the runtime.
    pub fn refresh(&mut self) -> Result<(), RuntimeError> {
        let offers = self.offers();
        let filter = if offers.is_empty() {
            OpsFilter::default()
        } else {
            OpsFilter { fillable_by: Some(offers), ..OpsFilter::default() }
        };
        self.ops = self.runtime.ops(&self.caller, filter)?;
        Ok(())
    }

    /// Opens a real table file or Zarr folder from disk via `garnish-io`.
    pub fn open_path(&mut self, path: PathBuf) {
        let name =
            path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
        match garnish_io::read_table(&path) {
            Ok(table) => {
                if !self.opened_paths.contains(&path) {
                    self.opened_paths.insert(0, path.clone());
                }
                let loaded = LoadedTable::from_table(name.clone(), Some(path), false, table);
                self.set_loaded_table(loaded, None);
                self.status = format!("Opened {name}");
                self.error = None;
            }
            Err(e) => {
                self.error = Some(format!("{name}: {e}"));
                self.status = format!("Could not open {name}");
            }
        }
    }

    /// Loads one of the 3 bundled scientific datasets as the active table and figure.
    pub fn load_example(&mut self, kind: ExampleKind) {
        let Some(table) = kind.build_table() else {
            return;
        };
        let loaded = LoadedTable::from_table(kind.title().to_string(), None, true, table);
        self.plot_kind = match kind {
            ExampleKind::Iris => PlotKind::Boxplot,
            ExampleKind::ToothGrowth => PlotKind::Boxplot,
            ExampleKind::StudentSleep => PlotKind::Boxplot,
        };
        self.set_loaded_table(loaded, Some(kind));
        self.status = format!("Loaded {}", kind.title());
        self.error = None;
    }

    /// Closes the active table and returns Data to the homepage.
    pub fn close_table(&mut self) {
        self.raw_table = None;
        self.active_table = None;
        self.curation_steps.clear();
        self.curation_reports.clear();
        self.derived_columns.clear();
        self.active_example = None;
        self.selected_value_col = None;
        self.selected_group_col = None;
        self.active_figure = None;
        self.active_scene = None;
        self.status = "Ready".into();
        let _ = self.refresh();
    }

    pub(crate) fn set_loaded_table(&mut self, loaded: LoadedTable, example: Option<ExampleKind>) {
        self.raw_table = Some(loaded.clone());
        self.curation_steps.clear();
        self.curation_reports.clear();
        self.derived_columns.clear();
        self.apply_active_table(loaded, example);
    }

    fn apply_active_table(&mut self, loaded: LoadedTable, example: Option<ExampleKind>) {
        let val_col = self
            .selected_value_col
            .as_ref()
            .filter(|name| loaded.columns.iter().any(|c| &c.name == *name && c.is_numeric))
            .cloned()
            .or_else(|| {
                loaded
                    .columns
                    .iter()
                    .find(|c| c.role == Role::Measure && c.is_numeric)
                    .or_else(|| loaded.columns.iter().find(|c| c.is_numeric))
                    .map(|c| c.name.clone())
            });
        let grp_col = self
            .selected_group_col
            .as_ref()
            .filter(|name| loaded.columns.iter().any(|c| &c.name == *name))
            .cloned()
            .or_else(|| {
                loaded
                    .columns
                    .iter()
                    .find(|c| c.role == Role::Group)
                    .or_else(|| loaded.columns.iter().find(|c| !c.is_numeric))
                    .or_else(|| loaded.columns.iter().find(|c| Some(&c.name) != val_col.as_ref()))
                    .map(|c| c.name.clone())
            });

        self.selected_value_col = val_col;
        self.selected_group_col = grp_col;
        self.active_table = Some(loaded);
        self.active_example = example;
        self.rebuild_figure();
        self.ensure_session_views();
        if self.session.analyses.is_empty() {
            self.new_analysis("garnish:welch_anova");
        }
        // The views draw the new table: their outputs are stale
        self.view_stamps.clear();
        let _ = self.refresh();
    }

    /// Whether any non-destructive Polars curation step is currently enabled.
    pub fn has_active_curation(&self) -> bool {
        self.curation_steps.iter().any(|s| s.enabled)
    }

    /// Adds a non-destructive Polars curation step, recomputes the curated table, and returns its id.
    pub fn add_curation_step(&mut self, kind: CurationOpKind) -> u64 {
        let id = self.next_curation_id;
        self.next_curation_id += 1;
        self.curation_steps.push(CurationStep { id, enabled: true, kind });
        self.recompute_curated_table();
        id
    }

    pub fn toggle_curation_step(&mut self, id: u64) {
        if let Some(step) = self.curation_steps.iter_mut().find(|s| s.id == id) {
            step.enabled = !step.enabled;
            self.recompute_curated_table();
        }
    }

    pub fn update_curation_step(&mut self, id: u64, kind: CurationOpKind) {
        if let Some(step) = self.curation_steps.iter_mut().find(|s| s.id == id) {
            step.kind = kind;
            self.recompute_curated_table();
        }
    }

    pub fn remove_curation_step(&mut self, id: u64) {
        self.curation_steps.retain(|s| s.id != id);
        self.recompute_curated_table();
    }

    pub fn move_curation_step(&mut self, idx: usize, delta: isize) {
        let next = idx as isize + delta;
        if next >= 0 && (next as usize) < self.curation_steps.len() {
            self.curation_steps.swap(idx, next as usize);
            self.recompute_curated_table();
        }
    }

    pub fn reset_curation(&mut self) {
        for s in &mut self.curation_steps {
            s.enabled = false;
        }
        self.recompute_curated_table();
    }

    /// Re-runs the non-destructive Polars curation steps on `raw_table` and updates `active_table`.
    pub fn recompute_curated_table(&mut self) {
        let Some(raw) = self.raw_table.clone() else { return };
        let out = garnish_core::apply_curation(&raw.table, &self.curation_steps);
        self.curation_reports = out.reports;
        self.derived_columns = out.derived_columns;
        let curated = LoadedTable::from_table(raw.name.clone(), raw.path.clone(), raw.is_example, out.table);
        let ex = self.active_example;
        let active_count = self.curation_steps.iter().filter(|s| s.enabled).count();
        self.status = if active_count == 0 {
            format!("{} ({} rows · raw source)", curated.name, curated.preview.total_rows)
        } else {
            format!(
                "{}: {} → {} rows ({} active Polars op{})",
                curated.name,
                raw.preview.total_rows,
                curated.preview.total_rows,
                active_count,
                if active_count == 1 { "" } else { "s" }
            )
        };
        self.apply_active_table(curated, ex);
    }

    pub fn cycle_column_role(&mut self, col_name: &str) {
        if let Some(loaded) = &mut self.active_table {
            let mut meta = loaded.table.meta(col_name);
            meta.role = match meta.role {
                Role::Measure => Role::Group,
                Role::Group => Role::Id,
                Role::Id => Role::Other,
                Role::Other => Role::Measure,
            };
            let _ = loaded.table.set_meta(col_name, meta);
            loaded.refresh_columns();
        }
    }

    pub fn set_value_col(&mut self, col: String) {
        self.selected_value_col = Some(col);
        self.rebuild_figure();
    }

    pub fn set_group_col(&mut self, col: String) {
        self.selected_group_col = Some(col);
        self.rebuild_figure();
    }

    pub fn set_plot_kind(&mut self, kind: PlotKind) {
        self.plot_kind = kind;
        self.rebuild_figure();
    }

    pub fn set_figure_theme(&mut self, theme: ThemeName) {
        self.active_theme = theme;
        self.rebuild_figure();
        self.status = format!("Figure theme set to {theme:?}");
    }

    pub fn rebuild_figure(&mut self) {
        let Some(loaded) = &self.active_table else {
            self.active_figure = None;
            self.active_scene = None;
            return;
        };
        let Some(y_col) = self.selected_value_col.as_deref() else {
            return;
        };
        let x_col = self.selected_group_col.as_deref().unwrap_or(y_col);

        let mut base = figure().aes(aes().x(x_col).y(y_col).color(x_col));
        base = match self.plot_kind {
            PlotKind::Boxplot => {
                base + geom_boxplot().width(0.45).alpha(0.75)
                    + geom_point().position(jitter(0.10)).size(3.0).alpha(0.75)
            }
            PlotKind::Violin => {
                base + geom_violin().width(0.6).alpha(0.65) + geom_point().position(jitter(0.08)).size(2.8).alpha(0.75)
            }
            PlotKind::Points => base + geom_point().size(4.0).alpha(0.85),
            PlotKind::Line => base + geom_line().size(2.0) + geom_point().size(3.5),
            PlotKind::Bar => base + geom_bar().width(0.55).alpha(0.8),
        };
        let fig = base
            .title(&loaded.name)
            .x_label(&loaded.table.axis_label(x_col))
            .y_label(&loaded.table.axis_label(y_col))
            .theme(self.active_theme)
            .size(680.0, 440.0);

        if let Ok(built) = garnish_plot::build(&fig, &loaded.table) {
            let scene = garnish_plot::layout::layout(&built, &fig);
            self.active_figure = Some(fig.clone());
            self.active_scene = Some(scene.clone());
            // Keep the first figure auto-generated when the gallery is empty
            if self.figures.is_empty() {
                let id = self.next_figure_id;
                self.next_figure_id += 1;
                self.figures.push(SavedFigure {
                    id,
                    title: format!("{} ({})", loaded.name, self.plot_kind.label()),
                    subtitle: format!("{y_col} by {x_col} · {:?}", self.active_theme),
                    plot_kind: self.plot_kind,
                    theme: self.active_theme,
                    figure: fig,
                    scene,
                    view_id: None,
                });
                self.pinned_figures.push(id);
            }
        }
    }

    /// Generates a new figure snapshot from the active table/settings and adds it to the Figures
    /// gallery and visualization container.
    pub fn add_generated_figure(&mut self) {
        let Some(loaded_name) = self.active_table.as_ref().map(|t| t.name.clone()) else {
            return;
        };
        self.rebuild_figure();
        let (Some(fig), Some(scene)) = (self.active_figure.clone(), self.active_scene.clone()) else {
            return;
        };
        let y_col = self.selected_value_col.as_deref().unwrap_or("value");
        let x_col = self.selected_group_col.as_deref().unwrap_or(y_col);
        let id = self.next_figure_id;
        self.next_figure_id += 1;
        self.figures.push(SavedFigure {
            id,
            title: format!("Fig {id}: {loaded_name} ({})", self.plot_kind.label()),
            subtitle: format!("{y_col} by {x_col} · {:?}", self.active_theme),
            plot_kind: self.plot_kind,
            theme: self.active_theme,
            figure: fig,
            scene,
            view_id: None,
        });
        if !self.pinned_figures.contains(&id) {
            self.pinned_figures.push(id);
        }
        self.status = format!("Added Figure {id} to Figures");
    }

    /// Toggles whether a generated figure is shown in the right-hand visualization container.
    pub fn toggle_pin_figure(&mut self, id: usize) {
        if let Some(pos) = self.pinned_figures.iter().position(|&x| x == id) {
            self.pinned_figures.remove(pos);
        } else {
            self.pinned_figures.push(id);
        }
    }

    pub fn export_active_svg(&mut self, path: &Path) -> Result<(), String> {
        let Some(loaded) = &self.active_table else {
            return Err("No table open to export".into());
        };
        let Some(fig) = &self.active_figure else {
            return Err("No figure to export".into());
        };
        let svg = garnish_plot::render_svg(fig, &loaded.table).map_err(|e| e.to_string())?;
        std::fs::write(path, svg).map_err(|e| e.to_string())?;
        self.status = format!("Exported SVG to {}", path.display());
        Ok(())
    }

    /// Adds a step to the Pipeline chain.
    pub fn add_pipeline_step(&mut self, op: StatOp) {
        let id = self.next_step_id;
        self.next_step_id += 1;
        self.pipeline.push(PipelineStep { id, op, last_headline: None });
        self.selected_step = Some(self.pipeline.len() - 1);
    }

    /// Removes a step from the Pipeline chain by index.
    pub fn remove_pipeline_step(&mut self, index: usize) {
        if index < self.pipeline.len() {
            self.pipeline.remove(index);
            self.selected_step = if self.pipeline.is_empty() { None } else { Some(index.min(self.pipeline.len() - 1)) };
        }
    }

    /// Attaches a runtime factory so Settings → Compute can hot-switch compute targets.
    pub fn with_runtime_factory(mut self, factory: RuntimeFactory) -> Self {
        self.runtime_factory = Some(factory);
        self
    }

    /// The console cell's input, prepared off the UI thread ([`ConsoleInput::prepare`]).
    pub fn console_input(&mut self) -> Result<ConsoleInput, String> {
        let loaded = self.active_table.as_ref().ok_or("Open a table first.")?;
        Ok(ConsoleInput { dir: self.workspace.join(".garnish").join("console"), table: loaded.table.clone(), name: loaded.name.clone() })
    }

    /// The next figure id.
    pub(crate) fn next_figure_id_bump(&mut self) -> usize {
        let id = self.next_figure_id;
        self.next_figure_id += 1;
        id
    }

    /// Re-probes compute availability for `preferred` (`None` = Automatic) and hot-rebuilds the
    /// runtime when a factory is registered.
    pub fn switch_compute_runtime(&mut self, preferred: Option<String>) {
        let state = device::probe_compute(preferred.as_deref());
        if let Some(factory) = &self.runtime_factory {
            match factory(&self.workspace, state.active) {
                Ok(rt) => {
                    self.runtime = rt;
                    self.error = None;
                }
                Err(e) => {
                    self.error = Some(format!("Could not switch runtime: {e}"));
                }
            }
        }
        self.system.compute = state.label.clone();
        self.status = format!("Compute runtime: {}", state.label);
        self.compute = state;
        let _ = self.refresh();
    }

    /// Currently active colour palette.
    pub fn active_palette(&self) -> &session::PaletteSpec {
        self.palettes
            .iter()
            .find(|p| p.name == self.session.palette)
            .unwrap_or(&self.palettes[0])
    }

    /// Selects a palette by name.
    pub fn select_palette(&mut self, name: String) {
        self.session.palette = name.clone();
        self.status = format!("Palette set to {name}");
    }

    /// Adds (or replaces) a custom palette, saves it to `.garnish/palettes/`, and selects it.
    pub fn add_custom_palette(&mut self, palette: session::PaletteSpec) {
        let _ = session::save_custom_palette(&self.workspace, &palette);
        self.session.palette = palette.name.clone();
        if let Some(existing) = self.palettes.iter_mut().find(|p| p.name == palette.name) {
            *existing = palette;
        } else {
            self.palettes.push(palette);
        }
    }

    /// Ensures the Statistics dock has a sensible starting view when a table is open.
    pub fn ensure_session_views(&mut self) {
        let Some(loaded) = &self.active_table else {
            return;
        };
        self.session.source = Some(loaded.name.clone());
        if !self.session.views.is_empty() {
            return;
        }
        let num_cols: Vec<String> = loaded.columns.iter().filter(|c| c.is_numeric).map(|c| c.name.clone()).collect();
        let first = self.new_view(session::StatPlotKind::Box);
        self.session.views.push(first);
        if num_cols.len() >= 3 {
            // A PCA is a step that adds PC1, PC2; k-means adds cluster: the view is a scatter
            let mut v = self.new_view(session::StatPlotKind::Scatter);
            v.x = Some("PC1".into());
            v.y = Some("PC2".into());
            v.color_by = Some("cluster".into());
            v.groups = None;
            v.columns = num_cols;
            v.transforms = vec!["garnish:pca".into(), "garnish:kmeans".into()];
            v.test_id = String::new();
            self.session.views.push(v);
        }
        self.selected_view_id = self.session.views.first().map(|v| v.id).unwrap_or(0);
    }

    /// A new view of `kind` on the active table's chosen columns (not added).
    pub fn new_view(&mut self, kind: session::StatPlotKind) -> session::StatViewDoc {
        let cols: Vec<(String, bool)> = self.active_table.as_ref().map(|t| t.columns.iter().map(|c| (c.name.clone(), c.is_numeric)).collect()).unwrap_or_default();
        let nums: Vec<String> = cols.iter().filter(|c| c.1).map(|c| c.0.clone()).collect();
        let id = self.next_stat_view_id.max(1);
        self.next_stat_view_id = id + 1;
        let y = self.selected_value_col.clone().or_else(|| nums.first().cloned());
        let x = nums.iter().find(|n| Some(*n) != y.as_ref()).cloned();
        let groups = if kind.by_groups() || kind == session::StatPlotKind::Histogram { self.selected_group_col.clone() } else { None };
        let test = match kind {
            session::StatPlotKind::Scatter => "garnish:correlation",
            session::StatPlotKind::Line => "garnish:linear_regression",
            session::StatPlotKind::Histogram => "garnish:shapiro_wilk",
            _ => "garnish:welch_anova",
        };
        session::StatViewDoc {
            id,
            analysis: None,
            kind,
            x,
            y,
            z: None,
            groups: groups.clone(),
            color_by: if kind.numeric_x() { self.selected_group_col.clone() } else { groups },
            size_by: None,
            pair_by: None,
            columns: nums,
            show_points: true,
            show_ci: false,
            bins: 24,
            stacked: false,
            transforms: Vec::new(),
            test_id: test.into(),
            provider: "garnish".into(),
            draw_overlay: true,
            bracket_style: session::BracketStyle::default(),
            step_params: Default::default(),
            style: Default::default(),
        }
    }

    /// Adds a view of `kind` and selects it.
    pub fn add_stat_view(&mut self, kind: session::StatPlotKind) {
        let v = self.new_view(kind);
        self.selected_view_id = v.id;
        self.session.views.push(v);
    }

    /// Live `guide::assess` assumption checks for the active table and selected columns.
    pub fn current_data_checks(&self) -> Vec<session::DataCheckItem> {
        let (Some(loaded), Some(y)) = (&self.active_table, self.selected_value_col.as_deref()) else {
            return Vec::new();
        };
        session::compute_data_checks(&loaded.table, y, self.selected_group_col.as_deref())
    }

    /// Returns the shipped Markdown explainer for any `garnish:*` operation.
    pub fn op_explainer(&self, op_id: &str) -> &'static str {
        garnish_operations::defs()
            .iter()
            .find(|d| d.spec.id == op_id)
            .map(|d| d.doc)
            .unwrap_or("# Operation\n\nNo documentation available for this operation.")
    }

    /// Lists available providers: `garnish` plus any user `.garnish/ops/*.py` script names.
    pub fn available_providers(&self) -> Vec<String> {
        let mut out = vec!["garnish".into()];
        for path in self.list_scripts() {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                out.push(format!("script:{stem}"));
            }
        }
        out
    }

    /// Runs a runtime op on a disk path through `kitchen-client::Runtime`.
    pub fn run_runtime_op(
        &mut self,
        op_id: &str,
        path: PathBuf,
        params: BTreeMap<String, ParamValue>,
    ) -> Result<RunRecord, RuntimeError> {
        let mut filling = BTreeMap::new();
        filling.insert(
            "table".to_string(),
            Source::Path { path, ty: PortType::Table.contract(), format: Format::parse("csv").expect("valid format") },
        );
        let run_id = self.runtime.run(&self.caller, Target::Op { op: op_id.to_string(), params }, filling)?;
        let record = self.runtime.wait(&self.caller, &run_id)?;
        self.status = format!("Completed {} ({})", record.op.id, run_id);
        self.runs.insert(0, record.clone());
        Ok(record)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_titles_match_design_system() {
        let titles: Vec<&str> = Screen::ALL.into_iter().map(Screen::title).collect();
        assert_eq!(titles, vec!["Data", "Statistics", "Figures", "Analyses", "Pipeline", "Code"]);
    }

    #[test]
    fn classic_datasets_load_real_rows() {
        let iris = ExampleKind::Iris.build_table().expect("iris");
        assert_eq!(iris.height(), 150);
        let tooth = ExampleKind::ToothGrowth.build_table().expect("toothgrowth");
        assert_eq!(tooth.height(), 60);
        let sleep = ExampleKind::StudentSleep.build_table().expect("sleep");
        assert_eq!(sleep.height(), 20);
    }
}
