//! Headless-testable MVVM view-models for garnish (kitchen decision 0010).
//!
//! View-models own screen state, loaded tables, statistical analyses, figure builders, pipelines,
//! and script-op files—with zero GPUI dependency so everything can be tested headlessly.

pub mod datasets;
pub mod jobs;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use garnish_core::{Role, Table};
use garnish_model::PortType;
use garnish_ops::describe::Describe;
use garnish_ops::pairwise::Pairwise;
use garnish_ops::result::TestResult;
use garnish_plot::builder::{aes, figure, geom_bar, geom_boxplot, geom_line, geom_point, geom_violin, jitter};
use garnish_plot::scene::{Scene, Shape};
use garnish_plot::{Figure, ThemeName};
use kitchen_client::{Caller, OpsFilter, Runtime, RuntimeError, Source, SourceEntry, Target};
use kitchen_contract::{Format, OpSpec, ParamValue, RunRecord, Type};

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
    Describe,
    PairwiseWelch,
    OneWayAnova,
    KruskalWallis,
    ShapiroWilk,
    TukeyHsd,
}

impl StatOp {
    pub const ALL: [StatOp; 6] = [
        StatOp::Describe,
        StatOp::PairwiseWelch,
        StatOp::OneWayAnova,
        StatOp::KruskalWallis,
        StatOp::ShapiroWilk,
        StatOp::TukeyHsd,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Describe => "Describe",
            Self::PairwiseWelch => "Pairwise Welch t",
            Self::OneWayAnova => "One-way ANOVA",
            Self::KruskalWallis => "Kruskal–Wallis",
            Self::ShapiroWilk => "Shapiro–Wilk",
            Self::TukeyHsd => "Tukey HSD",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::Describe => "Count, mean, SD, median, IQR, min and max per group.",
            Self::PairwiseWelch => "Pairwise Welch's t-tests with Holm adjustment.",
            Self::OneWayAnova => "One-way analysis of variance (F-statistic and p-value).",
            Self::KruskalWallis => "Non-parametric rank-based comparison across groups.",
            Self::ShapiroWilk => "Test of normality on the selected numeric column.",
            Self::TukeyHsd => "Tukey honestly significant difference post-hoc comparisons.",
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

fn format_test_headline(r: &TestResult) -> String {
    let df_part = match (r.df, r.df2) {
        (Some(d1), Some(d2)) => format!("({d1:.0}, {d2:.0})"),
        (Some(d1), None) => format!("({d1:.1})"),
        _ => String::new(),
    };
    let p_part = if r.p_value < 0.0001 { "p < 0.0001".to_string() } else { format!("p = {:.4}", r.p_value) };
    format!("{} {}{} = {:.3}, {}", r.test, r.statistic_name, df_part, r.statistic, p_part)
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
}

/// Root ViewModel for a garnish workspace window.
pub struct AppViewModel {
    runtime: Arc<dyn Runtime>,
    caller: Caller,
    pub workspace: PathBuf,
    pub screen: Screen,
    pub system: SystemInfo,
    pub sources: Vec<SourceEntry>,
    pub opened_paths: Vec<PathBuf>,
    pub active_table: Option<LoadedTable>,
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
        let example_previews = ExampleKind::ALL.into_iter().map(|kind| (kind, kind.preview_glyph())).collect();
        let mut vm = Self {
            runtime,
            caller: Caller::new("local", "garnish-app"),
            workspace,
            screen: Screen::Data,
            system: SystemInfo::detect(compute_label),
            sources: Vec::new(),
            opened_paths: Vec::new(),
            active_table: None,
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
        self.active_table = None;
        self.active_example = None;
        self.selected_value_col = None;
        self.selected_group_col = None;
        self.active_figure = None;
        self.active_scene = None;
        self.status = "Ready".into();
        let _ = self.refresh();
    }

    pub(crate) fn set_loaded_table(&mut self, loaded: LoadedTable, example: Option<ExampleKind>) {
        let val_col = loaded
            .columns
            .iter()
            .find(|c| c.role == Role::Measure && c.is_numeric)
            .or_else(|| loaded.columns.iter().find(|c| c.is_numeric))
            .map(|c| c.name.clone());
        let grp_col = loaded
            .columns
            .iter()
            .find(|c| c.role == Role::Group)
            .or_else(|| loaded.columns.iter().find(|c| !c.is_numeric))
            .or_else(|| loaded.columns.iter().find(|c| Some(&c.name) != val_col.as_ref()))
            .map(|c| c.name.clone());

        self.selected_value_col = val_col;
        self.selected_group_col = grp_col;
        self.active_table = Some(loaded);
        self.active_example = example;
        self.rebuild_figure();
        let _ = self.refresh();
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

    /// Executes every step in `self.pipeline` sequentially on `self.active_table`.
    pub fn run_pipeline(&mut self) {
        if self.active_table.is_none() {
            self.error = Some("Open a table or pick an example on Data before running the pipeline.".into());
            return;
        }
        let ops: Vec<StatOp> = self.pipeline.iter().map(|s| s.op).collect();
        for (i, op) in ops.into_iter().enumerate() {
            self.run_stat(op);
            if let Some(latest) = self.analyses.first() {
                if let Some(step) = self.pipeline.get_mut(i) {
                    step.last_headline = Some(latest.headline.clone());
                }
            }
        }
        self.status = format!("Pipeline completed ({} steps)", self.pipeline.len());
    }

    /// Runs a real statistical operation from `garnish-ops` on the currently active table.
    pub fn run_stat(&mut self, op: StatOp) {
        let Some(loaded) = &self.active_table else {
            self.error = Some("Open a table first before running statistics.".into());
            return;
        };
        let Some(val) = self.selected_value_col.clone() else {
            self.error = Some("Select a numeric value column first.".into());
            return;
        };
        let group = self.selected_group_col.clone();
        let by: Vec<&str> = group.as_deref().into_iter().collect();

        let res: Result<AnalysisEntry, String> = match op {
            StatOp::Describe => garnish_ops::describe::describe_table(&loaded.table, &val, &by, Describe::default())
                .map(|tbl| AnalysisEntry {
                    title: format!(
                        "Describe `{val}`{}",
                        group.as_deref().map(|g| format!(" by `{g}`")).unwrap_or_default()
                    ),
                    table_name: loaded.name.clone(),
                    headline: format!("{} summary group(s) computed for `{val}`", tbl.height()),
                    grid: Some(TableGrid::from_table(&tbl, 50)),
                })
                .map_err(|e| e.to_string()),
            StatOp::PairwiseWelch => {
                if by.is_empty() {
                    Err("Pairwise Welch t-test requires a grouping column.".into())
                } else {
                    garnish_ops::pairwise::pairwise_table(&loaded.table, &val, &by, Pairwise::default())
                        .map(|tbl| AnalysisEntry {
                            title: format!("Pairwise Welch t-test (`{val}` by `{}`)", by[0]),
                            table_name: loaded.name.clone(),
                            headline: format!("{} pairwise comparison(s) computed", tbl.height()),
                            grid: Some(TableGrid::from_table(&tbl, 50)),
                        })
                        .map_err(|e| e.to_string())
                }
            }
            StatOp::OneWayAnova => {
                if by.is_empty() {
                    Err("One-way ANOVA requires a grouping column.".into())
                } else {
                    garnish_ops::anova::one_way_table(&loaded.table, &val, &by)
                        .map(|r| {
                            let headline = format_test_headline(&r);
                            let tbl = garnish_ops::result::results_table(&[(format!("{val} ~ {}", by[0]), r)]).ok();
                            AnalysisEntry {
                                title: format!("One-way ANOVA (`{val}` by `{}`)", by[0]),
                                table_name: loaded.name.clone(),
                                headline,
                                grid: tbl.map(|t| TableGrid::from_table(&t, 20)),
                            }
                        })
                        .map_err(|e| e.to_string())
                }
            }
            StatOp::KruskalWallis => {
                if by.is_empty() {
                    Err("Kruskal–Wallis requires a grouping column.".into())
                } else {
                    loaded
                        .table
                        .groups(&val, &by)
                        .map_err(|e| e.to_string())
                        .and_then(|groups| {
                            let slices: Vec<&[f64]> = groups.iter().map(|g| g.values.as_slice()).collect();
                            garnish_ops::nonparametric::kruskal_wallis(&slices).map_err(|e| e.to_string())
                        })
                        .map(|r| {
                            let headline = format_test_headline(&r);
                            let tbl = garnish_ops::result::results_table(&[(format!("{val} ~ {}", by[0]), r)]).ok();
                            AnalysisEntry {
                                title: format!("Kruskal–Wallis (`{val}` by `{}`)", by[0]),
                                table_name: loaded.name.clone(),
                                headline,
                                grid: tbl.map(|t| TableGrid::from_table(&t, 20)),
                            }
                        })
                }
            }
            StatOp::ShapiroWilk => loaded
                .table
                .values(&val)
                .map_err(|e| e.to_string())
                .and_then(|vals| {
                    let clean: Vec<f64> = vals.into_iter().flatten().filter(|x| x.is_finite()).collect();
                    garnish_ops::normality::shapiro_wilk(&clean).map_err(|e| e.to_string())
                })
                .map(|r| {
                    let headline = format_test_headline(&r);
                    let tbl = garnish_ops::result::results_table(&[(val.clone(), r)]).ok();
                    AnalysisEntry {
                        title: format!("Shapiro–Wilk normality (`{val}`)"),
                        table_name: loaded.name.clone(),
                        headline,
                        grid: tbl.map(|t| TableGrid::from_table(&t, 20)),
                    }
                }),
            StatOp::TukeyHsd => {
                if by.is_empty() {
                    Err("Tukey HSD requires a grouping column.".into())
                } else {
                    garnish_ops::posthoc::tukey_hsd_table(&loaded.table, &val, &by)
                        .map(|tbl| AnalysisEntry {
                            title: format!("Tukey HSD (`{val}` by `{}`)", by[0]),
                            table_name: loaded.name.clone(),
                            headline: format!("{} Tukey HSD pairwise comparison(s)", tbl.height()),
                            grid: Some(TableGrid::from_table(&tbl, 50)),
                        })
                        .map_err(|e| e.to_string())
                }
            }
        };

        match res {
            Ok(entry) => {
                self.status = entry.headline.clone();
                self.error = None;
                self.analyses.insert(0, entry);
            }
            Err(msg) => {
                self.error = Some(msg.clone());
                self.status = msg;
            }
        }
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
