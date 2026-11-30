//! Headless-testable MVVM view-models for garnish (kitchen decision 0010).
//!
//! View-models own screen state, declare the types each screen offers (`offers`), and talk to the
//! backend **only through [`kitchen_client::Runtime`]**—never directly to GPUI, `kitchen-engine`,
//! or `kitchen-store`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use garnish_model::PortType;
use garnish_plot::Figure;
use kitchen_client::{Caller, OpsFilter, Runtime, RuntimeError, Source, SourceEntry, Target};
use kitchen_contract::{OpSpec, ParamValue, RunRecord, Type};

/// The top-level workspaces of the garnish application.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Screen {
    #[default]
    Explore,
    Statistics,
    Figures,
    Pipeline,
    Code,
    Agent,
}

impl Screen {
    pub const ALL: [Screen; 6] = [
        Screen::Explore,
        Screen::Statistics,
        Screen::Figures,
        Screen::Pipeline,
        Screen::Code,
        Screen::Agent,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Screen::Explore => "Explore",
            Screen::Statistics => "Statistics",
            Screen::Figures => "Figures",
            Screen::Pipeline => "Pipeline",
            Screen::Code => "Code",
            Screen::Agent => "Agent",
        }
    }
}

/// Root ViewModel for a garnish workspace window.
pub struct AppViewModel {
    runtime: Arc<dyn Runtime>,
    caller: Caller,
    pub workspace: PathBuf,
    pub screen: Screen,
    pub sources: Vec<SourceEntry>,
    pub selected_source: Option<usize>,
    pub ops: Vec<OpSpec>,
    pub active_figure: Option<Figure>,
    pub last_run: Option<RunRecord>,
    pub status: String,
}

impl AppViewModel {
    pub fn new(runtime: Arc<dyn Runtime>, workspace: PathBuf) -> Self {
        let mut vm = Self {
            runtime,
            caller: Caller::new("local", "garnish-app"),
            workspace,
            screen: Screen::Explore,
            sources: Vec::new(),
            selected_source: None,
            ops: Vec::new(),
            active_figure: None,
            last_run: None,
            status: "Ready".into(),
        };
        let _ = vm.refresh();
        vm
    }

    /// Context types currently offered by the active screen (used to filter `ops` via `fillable_by`).
    pub fn offers(&self) -> Vec<Type> {
        let mut out = Vec::new();
        if self.selected_source.is_some() {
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
        self.last_run = Some(record.clone());
        Ok(record)
    }
}
