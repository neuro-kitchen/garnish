//! The runtime: the console's input, switching the compute device, op explainers, running an op.

use std::collections::BTreeMap;
use std::path::PathBuf;

use garnish_model::PortType;
use kitchen_client::{RuntimeError, Source, Target};
use kitchen_contract::{Format, ParamValue, RunRecord};

use crate::{AppViewModel, device};

impl AppViewModel {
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

    /// Whether work that may not fit in memory runs too, the other way than now.
    pub fn toggle_run_anyway(&mut self) {
        let on = !garnish_operations::memory::runs_anyway();
        garnish_operations::memory::run_anyway(on);
        self.status =
            if on { "Work that may not fit in memory runs too" } else { "Work that may not fit in memory is refused" }
                .into();
    }

    /// Reads the script ops again (one was saved): the runtime and its operations.
    pub fn reload_scripts(&mut self) {
        if let Some(factory) = &self.runtime_factory {
            match factory(&self.workspace, self.compute.active) {
                Ok(rt) => self.runtime = rt,
                Err(e) => self.error = Some(format!("Could not read the scripts: {e}")),
            }
        }
        let _ = self.refresh();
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
