//! Headless-testable MVVM view-models for garnish (kitchen decision 0010).
//!
//! View-models own screen state, declare the types each screen offers (`offers`), and talk to the
//! backend **only through [`kitchen_client::Runtime`]**—never directly to GPUI, `kitchen-engine`,
//! or `kitchen-store`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use garnish_core::{ColumnData, Table};
use garnish_model::PortType;
use garnish_plot::builder::{aes, bracket, figure, geom_boxplot, geom_line, geom_point, jitter, stars};
use garnish_plot::scene::Scene;
use garnish_plot::{Figure, ThemeName};
use kitchen_client::{Caller, OpsFilter, Runtime, RuntimeError, Source, SourceEntry, Target};
use kitchen_contract::{OpSpec, ParamValue, RunRecord, Type};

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
    pub const ALL: [Screen; 6] = [
        Screen::Data,
        Screen::Statistics,
        Screen::Figures,
        Screen::Analyses,
        Screen::Pipeline,
        Screen::Code,
    ];

    pub fn id(self) -> &'static str {
        match self {
            Screen::Data => "data",
            Screen::Statistics => "statistics",
            Screen::Figures => "figures",
            Screen::Analyses => "analyses",
            Screen::Pipeline => "pipeline",
            Screen::Code => "code",
        }
    }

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

/// Built-in starter examples shown on the Data homepage (generated locally; nothing downloaded).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExampleKind {
    FiringRates,
    DoseResponse,
    BeforeAfter,
}

impl ExampleKind {
    pub const ALL: [ExampleKind; 3] = [
        ExampleKind::FiringRates,
        ExampleKind::DoseResponse,
        ExampleKind::BeforeAfter,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Self::FiringRates => "Firing rates by condition",
            Self::DoseResponse => "Dose response",
            Self::BeforeAfter => "Before / after",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::FiringRates => "3 groups · n = 12 · one-way design",
            Self::DoseResponse => "6 doses · n = 8 · regression",
            Self::BeforeAfter => "paired · n = 14 · Wilcoxon",
        }
    }

    /// Builds the example [`Table`] and [`Figure`] at `(width, height)` in `theme`.
    pub fn build_scene(self, theme: ThemeName, width: f64, height: f64) -> Option<(Figure, Scene)> {
        let (table, fig) = match self {
            Self::FiringRates => {
                let groups = [
                    "Control", "Control", "Control", "Control", "Control", "Control", "Control", "Control",
                    "Control", "Control", "Control", "Control",
                    "Treatment", "Treatment", "Treatment", "Treatment", "Treatment", "Treatment", "Treatment",
                    "Treatment", "Treatment", "Treatment", "Treatment", "Treatment",
                    "Washout", "Washout", "Washout", "Washout", "Washout", "Washout", "Washout", "Washout",
                    "Washout", "Washout", "Washout", "Washout",
                ];
                let rates = vec![
                    11.4, 12.8, 10.9, 13.5, 12.1, 11.7, 12.4, 10.6, 13.1, 11.9, 12.6, 11.2,
                    18.2, 20.4, 19.1, 21.3, 17.9, 19.8, 20.7, 18.6, 19.5, 21.0, 18.8, 20.1,
                    13.9, 14.6, 12.8, 15.1, 14.2, 13.4, 14.8, 13.1, 14.0, 15.3, 13.6, 14.4,
                ];
                let table = Table::from_columns(vec![
                    ("condition", ColumnData::Text(groups.iter().map(|s| (*s).to_string()).collect())),
                    ("rate_hz", ColumnData::F64(rates)),
                ])
                .ok()?;
                let fig = (figure()
                    .aes(aes().x("condition").y("rate_hz").color("condition"))
                    + geom_boxplot().width(0.45).alpha(0.75)
                    + geom_point().position(jitter(0.10)).size(3.5).alpha(0.85))
                .title("Firing rates by condition (example)")
                .x_label("Condition")
                .y_label("Firing rate (Hz)")
                .add_bracket(bracket("Control", "Treatment", stars(0.0004)))
                .theme(theme)
                .size(width, height);
                (table, fig)
            }
            Self::DoseResponse => {
                let doses = vec![0.1, 0.3, 1.0, 3.0, 10.0, 30.0];
                let responses = vec![6.2, 14.8, 38.5, 71.2, 91.4, 96.8];
                let table = Table::from_columns(vec![
                    ("dose_um", ColumnData::F64(doses)),
                    ("response_pct", ColumnData::F64(responses)),
                ])
                .ok()?;
                let fig = (figure()
                    .aes(aes().x("dose_um").y("response_pct"))
                    + geom_line().color("#d55e00").size(2.0)
                    + geom_point().color("#0072b2").size(4.0))
                .title("Dose response (example)")
                .x_label("Dose (µM)")
                .y_label("Response (%)")
                .x_log10()
                .theme(theme)
                .size(width, height);
                (table, fig)
            }
            Self::BeforeAfter => {
                let mut subjects = Vec::new();
                let mut timepoints = Vec::new();
                let mut scores = Vec::new();
                let pairs = [
                    (4.2, 6.8), (5.1, 7.9), (3.8, 6.2), (6.0, 8.4), (4.7, 7.1),
                    (5.5, 8.8), (4.0, 6.5), (5.8, 9.1), (4.4, 7.3), (5.2, 8.0),
                    (3.9, 6.4), (6.2, 8.7), (4.9, 7.5), (5.3, 8.2),
                ];
                for (i, (before, after)) in pairs.into_iter().enumerate() {
                    let id = format!("S{:02}", i + 1);
                    subjects.push(id.clone());
                    timepoints.push("Before".to_string());
                    scores.push(before);
                    subjects.push(id);
                    timepoints.push("After".to_string());
                    scores.push(after);
                }
                let table = Table::from_columns(vec![
                    ("subject", ColumnData::Text(subjects)),
                    ("timepoint", ColumnData::Text(timepoints)),
                    ("score", ColumnData::F64(scores)),
                ])
                .ok()?;
                let fig = (figure()
                    .aes(aes().x("timepoint").y("score").color("timepoint").group("subject"))
                    + geom_line().color("#646a73").size(1.2).alpha(0.65)
                    + geom_point().size(4.0))
                .title("Before / after paired measurements (example)")
                .x_label("Timepoint")
                .y_label("Score")
                .add_bracket(bracket("Before", "After", stars(0.0001)))
                .theme(theme)
                .size(width, height);
                (table, fig)
            }
        };
        let built = garnish_plot::build(&fig, &table).ok()?;
        let scene = garnish_plot::layout::layout(&built, &fig);
        Some((fig, scene))
    }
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
        Self {
            drawing: "GPUI (hardware accelerated)".into(),
            threads,
            compute: compute_label.into(),
        }
    }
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
    pub selected_source: Option<usize>,
    pub ops: Vec<OpSpec>,
    pub active_figure: Option<Figure>,
    pub active_scene: Option<Scene>,
    pub active_example: Option<ExampleKind>,
    pub active_theme: ThemeName,
    pub example_previews: Vec<(ExampleKind, Scene)>,
    pub runs: Vec<RunRecord>,
    pub last_run: Option<RunRecord>,
    pub status: String,
}

impl AppViewModel {
    pub fn new(runtime: Arc<dyn Runtime>, workspace: PathBuf, compute_label: impl Into<String>) -> Self {
        let example_previews = ExampleKind::ALL
            .into_iter()
            .filter_map(|kind| kind.build_scene(ThemeName::Minimal, 240.0, 120.0).map(|(_, s)| (kind, s)))
            .collect();
        let mut vm = Self {
            runtime,
            caller: Caller::new("local", "garnish-app"),
            workspace,
            screen: Screen::Data,
            system: SystemInfo::detect(compute_label),
            sources: Vec::new(),
            opened_paths: Vec::new(),
            selected_source: None,
            ops: Vec::new(),
            active_figure: None,
            active_scene: None,
            active_example: None,
            active_theme: ThemeName::Nature,
            example_previews,
            runs: Vec::new(),
            last_run: None,
            status: "Ready".into(),
        };
        let _ = vm.refresh();
        vm.load_example(ExampleKind::FiringRates);
        vm
    }

    /// Context types currently offered by the active screen (used to filter `ops` via `fillable_by`).
    pub fn offers(&self) -> Vec<Type> {
        let mut out = Vec::new();
        if self.selected_source.is_some() || !self.opened_paths.is_empty() {
            out.push(PortType::Table.contract());
        }
        if self.active_figure.is_some() {
            out.push(PortType::Figure.contract());
        }
        out
    }

    /// Refreshes available ops from the runtime (filtered by current screen offers when any exist).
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

    /// Selects a screen and refreshes offered ops.
    pub fn select_screen(&mut self, screen: Screen) {
        self.screen = screen;
        let _ = self.refresh();
    }

    /// Selects a table source by index and refreshes offered ops.
    pub fn select_source(&mut self, index: Option<usize>) {
        self.selected_source = index.filter(|&i| i < self.sources.len());
        let _ = self.refresh();
    }

    /// Records a file or folder opened via File → Open….
    pub fn open_path(&mut self, path: PathBuf) {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        if !self.opened_paths.contains(&path) {
            self.opened_paths.push(path);
        }
        self.status = format!("Opened {name}");
        let _ = self.refresh();
    }

    /// Changes the active figure theme and re-renders the active example scene.
    pub fn set_figure_theme(&mut self, theme: ThemeName) {
        self.active_theme = theme;
        if let Some(kind) = self.active_example {
            self.load_example(kind);
        }
        self.status = format!("Figure theme set to {theme:?}");
    }

    /// Loads one of the built-in examples (tagged as an example).
    pub fn load_example(&mut self, kind: ExampleKind) {
        if let Some((fig, scene)) = kind.build_scene(self.active_theme, 640.0, 420.0) {
            self.active_figure = Some(fig);
            self.active_scene = Some(scene);
            self.active_example = Some(kind);
            self.status = format!("Loaded example: {}", kind.title());
        }
    }

    /// Runs a single op on the currently selected table source through `kitchen-client::Runtime`.
    pub fn run_op_on_selected(
        &mut self,
        op_id: &str,
        params: BTreeMap<String, ParamValue>,
    ) -> Result<RunRecord, RuntimeError> {
        let idx = self
            .selected_source
            .ok_or_else(|| RuntimeError::Invalid("no table source selected".into()))?;
        let src = &self.sources[idx];
        let full_path = self.workspace.join(&src.path);
        let mut filling = BTreeMap::new();
        filling.insert(
            "table".to_string(),
            Source::Path { path: full_path, ty: src.ty.clone(), format: src.format.clone() },
        );
        let run_id = self.runtime.run(&self.caller, Target::Op { op: op_id.to_string(), params }, filling)?;
        let record = self.runtime.wait(&self.caller, &run_id)?;
        self.status = format!("Completed {} ({})", record.op.id, run_id);
        self.runs.push(record.clone());
        self.last_run = Some(record.clone());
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
    fn all_three_examples_render_scenes() {
        for kind in ExampleKind::ALL {
            let (_fig, scene) = kind
                .build_scene(ThemeName::Nature, 480.0, 320.0)
                .expect("example should build");
            assert!(!scene.shapes.is_empty());
        }
    }
}
