//! Each Statistics view drawn and tested on its own, off the UI thread.
//!
//! A view's output (its plot, its checks, the columns it can map) is a [`ViewJob`]: made on the UI
//! thread from the view's document and the active table (cheap clones), run anywhere, taken back
//! with [`AppViewModel::take_view_output`]. A stamp (the view, the table, the theme and the
//! palette) says when an output is stale, so a view is only rebuilt when something it draws
//! changed. A view's steps that add columns (PCA, clustering) run first; the plot can map their
//! columns (PC1 × PC2 coloured by cluster is a scatter).
//!
//! A view's test runs through garnish's runtime ([`ViewTestJob`]), so it leaves a run record and an
//! identical run is reused; its result belongs to that view.

use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use garnish_core::compute::ComputeTarget;
use garnish_model::PortType;
use garnish_plot::scene::Scene;
use garnish_service::{DrawRequest, Drawn};
use kitchen_client::{Caller, Runtime, Source, Target};
use kitchen_contract::{Endpoint, Format, Node, ParamValue, Pipeline, RunRecord, RunStatus};
use serde_json::json;

use crate::calls::{Then, app_call};
use crate::{AnalysisEntry, AppViewModel};
use garnish_operations::guide::DataCheckItem;
use garnish_session::ViewDoc;

/// What a view shows.
#[derive(Debug, Clone, Default)]
pub struct ViewOutput {
    /// The plot (none when it cannot be drawn: then `error`).
    pub scene: Option<Scene>,
    /// The assumption checks for its test, on its data.
    pub checks: Vec<DataCheckItem>,
    /// Why it could not be drawn, or a step failed.
    pub error: Option<String>,
    /// Every column it can map: the table's, and those its steps add.
    pub columns: Vec<(String, bool)>,
    /// The tests that fit its question, best first, then the rest of their groups: (op, title,
    /// fits).
    pub tests: Vec<(String, String, bool)>,
}

/// The work that draws one view: the runtime draws it (`garnish.view.draw`) over its open table.
pub struct ViewJob {
    pub id: usize,
    pub stamp: u64,
    runtime: Arc<dyn Runtime>,
    caller: Caller,
    ask: DrawRequest,
}

impl ViewJob {
    /// Draws the view (blocking): its steps, its plot, its checks, the tests that fit.
    pub fn run(self) -> (usize, u64, ViewOutput) {
        let body = serde_json::to_value(&self.ask).unwrap_or_default();
        let out = match app_call(self.runtime.as_ref(), &self.caller, "garnish.view.draw", body)
            .and_then(|b| serde_json::from_value::<Drawn>(b).map_err(|e| e.to_string()))
        {
            Ok(d) => {
                ViewOutput { scene: d.scene, checks: d.checks, error: d.error, columns: d.columns, tests: d.tests }
            }
            Err(e) => ViewOutput { error: Some(e), ..Default::default() },
        };
        (self.id, self.stamp, out)
    }
}

/// A view's test, run through the runtime on the view's table (its steps' columns included).
pub struct ViewTestJob {
    pub id: usize,
    runtime: Arc<dyn Runtime>,
    caller: Caller,
    /// The runtime's table the view draws.
    table: String,
    view: ViewDoc,
}

impl ViewTestJob {
    /// Runs and waits (blocking): the test's result table as an analysis, and its record.
    pub fn run(self) -> (usize, Result<AnalysisEntry, String>, Option<RunRecord>) {
        let id = self.id;
        let go = || -> Result<(AnalysisEntry, RunRecord), String> {
            // The view's table (its steps done), kept by the runtime, as a file a run reads
            let vt = app_call(
                self.runtime.as_ref(),
                &self.caller,
                "garnish.view.table",
                json!({ "table": self.table, "view": self.view }),
            )?;
            let vt = vt["id"].as_str().ok_or("the view's table was not made")?.to_string();
            let written = app_call(
                self.runtime.as_ref(),
                &self.caller,
                "garnish.table.write",
                json!({ "table": vt, "path": format!(".garnish/tables/view_{}.parquet", self.view.id) }),
            )?;
            let path = std::path::PathBuf::from(written["path"].as_str().ok_or("the view's table was not written")?);
            let mut node = Node::new(self.view.test_id.clone());
            for (k, v) in self.view.step_params.get(&self.view.test_id).cloned().unwrap_or_default() {
                node = node.with(k, v);
            }
            if let Some(y) = &self.view.y {
                node.params.entry("value".into()).or_insert(ParamValue::Text(y.clone()));
                node.params.entry("y".into()).or_insert(ParamValue::Text(y.clone()));
            }
            if let Some(g) = &self.view.groups {
                node.params.entry("by".into()).or_insert(ParamValue::Text(g.clone()));
            }
            if let Some(x) = &self.view.x {
                node.params.entry("x".into()).or_insert(ParamValue::Text(x.clone()));
            }
            // Keep only the parameters the op takes
            let spec = garnish_operations::defs()
                .into_iter()
                .find(|d| d.spec.id == self.view.test_id)
                .ok_or_else(|| format!("{} is not an operation", self.view.test_id))?;
            node.params.retain(|k, _| spec.spec.params.iter().any(|p| &p.name == k));
            let mut g = Pipeline::new(garnish_model::APP);
            g.sources.insert("table".into(), PortType::Table.contract());
            g.nodes.insert("test".into(), node);
            g.connect(Endpoint::source("table"), Endpoint::port("test", "table"));
            g.outputs.insert("test".into(), Endpoint::port("test", "result"));
            let filling = BTreeMap::from([(
                "table".to_string(),
                Source::Path { path, ty: PortType::Table.contract(), format: Format("parquet".into()) },
            )]);
            let run =
                self.runtime.run(&self.caller, Target::Pipeline { pipeline: g }, filling).map_err(|e| e.to_string())?;
            let record = self.runtime.wait(&self.caller, &run).map_err(|e| e.to_string())?;
            if let RunStatus::Failed { why } = &record.status {
                return Err(why.clone());
            }
            let rid = record.outputs.get("test").ok_or("the test gave no result")?;
            let kept = crate::jobs::kept_result(self.runtime.as_ref(), &self.caller, "test", rid)?;
            let entry = AnalysisEntry {
                title: format!("{} · {}", spec.spec.title, self.view.title()),
                table_name: self.view.title(),
                headline: kept.line,
                grid: Some(kept.grid),
            };
            Ok((entry, record))
        };
        match go() {
            Ok((e, r)) => (id, Ok(e), Some(r)),
            Err(e) => (id, Err(e), None),
        }
    }
}

impl AppViewModel {
    /// The compute target to run steps on: the chosen one when it can run here, else the first
    /// usable compiled-in backend.
    pub fn usable_target(&self) -> ComputeTarget {
        let chosen = self.compute.active;
        if chosen.is_usable() { chosen } else { ComputeTarget::usable().first().copied().unwrap_or(chosen) }
    }

    /// A figure for Figures from view `id`: its plot with the publication theme, its style kept,
    /// linked to the view (its summary is the view's result). The runtime makes it; it is added
    /// when it answers.
    pub fn view_figure_for_paper(&mut self, id: usize) -> Result<(), String> {
        let view = self.session.views.iter().find(|v| v.id == id).cloned().ok_or("no such view")?;
        let loaded = self.active_table.as_ref().ok_or("no table open")?;
        let (handle, name) = (loaded.handle.clone(), loaded.name.clone());
        let palette = self.active_palette().colors.clone();
        let mut view = view;
        self.active_palette().apply_background(&mut view.style);
        let ask = garnish_service::FigureRequest {
            table: handle,
            view: view.clone(),
            palette,
            theme: self.active_theme,
            size: (680.0, 440.0),
        };
        let subtitle = format!("{} · {name}", view.steps_label());
        let title = view.title();
        self.status = format!("Making a figure of {title}…");
        self.call_app(
            "garnish.view.figure",
            serde_json::to_value(&ask).unwrap_or_default(),
            Then::ViewFigure { view: id, title, subtitle, doc: view },
        );
        Ok(())
    }

    fn view_stamp(&self, view: &ViewDoc, dark: bool) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(view).unwrap_or_default().hash(&mut h);
        self.active_table.as_ref().map(|t| t.id).hash(&mut h);
        dark.hash(&mut h);
        self.palette_of(view.id).colors.hash(&mut h);
        self.palette_of(view.id).background.hash(&mut h);
        h.finish()
    }

    /// The jobs for every view whose output is stale (not drawn yet, or changed), marking them
    /// pending so they are not started twice.
    pub fn stale_view_jobs(&mut self, dark: bool) -> Vec<ViewJob> {
        let Some(loaded) = self.active_table.as_ref() else { return Vec::new() };
        let table = loaded.handle.clone();
        let mut jobs = Vec::new();
        let figure = self.pipeline_figure.clone();
        for mut view in
            self.session.views.iter().cloned().chain(figure.iter().map(|f| f.view.clone())).collect::<Vec<_>>()
        {
            let pal = self.palette_of(view.id).clone();
            let theme = figure.as_ref().filter(|f| f.view.id == view.id).map(|f| f.theme);
            let own = figure.as_ref().filter(|f| f.view.id == view.id).and_then(|f| f.table.clone());
            let stamp = self.view_stamp(&view, dark);
            pal.apply_background(&mut view.style);
            let fresh =
                self.view_stamps.get(&view.id) == Some(&stamp) || self.view_pending.get(&view.id) == Some(&stamp);
            if fresh {
                continue;
            }
            self.view_pending.insert(view.id, stamp);
            let ask = DrawRequest {
                table: own.unwrap_or_else(|| table.clone()),
                view,
                dark,
                palette: pal.colors.clone(),
                theme,
            };
            jobs.push(ViewJob {
                id: ask.view.id,
                stamp,
                runtime: self.runtime.clone(),
                caller: self.caller.clone(),
                ask,
            });
        }
        jobs
    }

    /// Takes a view's output (dropped when the view changed again meanwhile).
    pub fn take_view_output(&mut self, id: usize, stamp: u64, out: ViewOutput) {
        if self.view_pending.get(&id) == Some(&stamp) {
            self.view_pending.remove(&id);
        }
        if self.view(id).is_some() {
            self.view_stamps.insert(id, stamp);
            self.view_outputs.insert(id, out);
        }
    }

    /// View `id`'s output.
    pub fn view_output(&self, id: usize) -> Option<&ViewOutput> {
        self.view_outputs.get(&id)
    }

    /// View `id`'s last test result.
    pub fn view_result(&self, id: usize) -> Option<&Result<AnalysisEntry, String>> {
        self.view_results.get(&id)
    }

    /// The job that runs view `id`'s test.
    pub fn view_test_job(&mut self, id: usize) -> Result<ViewTestJob, String> {
        let view = self.session.views.iter().find(|v| v.id == id).cloned().ok_or("no such view")?;
        if view.test_id.is_empty() {
            return Err("Choose a test for this view first.".into());
        }
        let table = self.active_table.as_ref().map(|t| t.handle.clone()).ok_or("Open a table first.")?;
        self.status = format!("Running {}…", view.steps_label());
        Ok(ViewTestJob { id, runtime: self.runtime.clone(), caller: self.caller.clone(), table, view })
    }

    /// Takes a view's test result: kept on the view, recorded, and listed in Analyses.
    pub fn take_view_test(&mut self, id: usize, result: Result<AnalysisEntry, String>, record: Option<RunRecord>) {
        if let Some(r) = record {
            self.runs.insert(0, r);
        }
        match &result {
            Ok(e) => {
                self.status = e.headline.clone();
                self.error = None;
                self.analyses.insert(0, e.clone());
            }
            Err(e) => {
                self.status = "The test failed".into();
                self.error = Some(e.clone());
            }
        }
        self.view_results.insert(id, result);
    }

    /// The selected view.
    pub fn selected_view(&self) -> Option<&ViewDoc> {
        self.session.views.iter().find(|v| v.id == self.selected_view_id).or_else(|| self.session.views.first())
    }

    /// Changes view `id` (its output is rebuilt; its old result no longer matches).
    pub fn edit_view(&mut self, id: usize, f: impl FnOnce(&mut ViewDoc)) {
        let figure = self.pipeline_figure.as_mut().map(|f| &mut f.view);
        if let Some(v) = figure.into_iter().chain(self.session.views.iter_mut()).find(|v| v.id == id) {
            let before = v.clone();
            f(v);
            if *v != before
                && (v.y != before.y
                    || v.groups != before.groups
                    || v.x != before.x
                    || v.test_id != before.test_id
                    || v.transforms != before.transforms)
            {
                self.view_results.remove(&id);
            }
        }
    }

    /// Removes view `id`.
    pub fn remove_view(&mut self, id: usize) {
        self.session.views.retain(|v| v.id != id);
        self.view_outputs.remove(&id);
        self.view_results.remove(&id);
        self.view_stamps.remove(&id);
        if self.selected_view_id == id {
            self.selected_view_id = self.session.views.first().map(|v| v.id).unwrap_or(0);
        }
    }

    /// Moves view `id` one place earlier (`-1`) or later (`1`).
    pub fn move_view(&mut self, id: usize, by: isize) {
        let Some(i) = self.session.views.iter().position(|v| v.id == id) else { return };
        let j = i as isize + by;
        if j >= 0 && (j as usize) < self.session.views.len() {
            self.session.views.swap(i, j as usize);
        }
    }

    /// The ops that fit the selected view's question, best first, then every op of the same
    /// groups (Tests, Models): the test list of the view, as the runtime worked it out when it
    /// drew the view (its data assessed there). Before that, the guide's picks from the columns.
    pub fn view_test_options(&self, view: &ViewDoc) -> Vec<(String, String, bool)> {
        use garnish_operations::guide::{Mapping, Var, suggest};
        if let Some(o) = self.view_output(view.id).filter(|o| !o.tests.is_empty()) {
            return o.tests.clone();
        }
        let cols = self.view_output(view.id).map(|o| o.columns.clone()).unwrap_or_default();
        let var = |name: &Option<String>| -> Option<Var> {
            let n = name.clone()?;
            let numeric = cols.iter().find(|c| c.0 == n).map(|c| c.1).unwrap_or(false);
            let levels = if numeric { 0 } else { self.active_table.as_ref().map(|t| t.levels(&n)).unwrap_or(0) };
            Some(Var { name: n, numeric, levels })
        };
        let m = Mapping {
            y: var(&view.y),
            x: if view.kind.numeric_x() {
                var(&view.x)
            } else if view.kind.uses_groups() {
                var(&view.groups)
            } else {
                None
            },
            pair_by: view.pair_by.clone(),
            ..Default::default()
        };
        let picks = suggest(&m, &Default::default());
        let defs = garnish_operations::defs();
        let title =
            |id: &str| defs.iter().find(|d| d.spec.id == id).map(|d| d.spec.title.clone()).unwrap_or_else(|| id.into());
        let mut out: Vec<(String, String, bool)> =
            picks.iter().map(|s| (s.op.to_string(), title(s.op), true)).collect();
        for d in &defs {
            let g = d.kind.group();
            if (g == "Tests" || g == "Models" || g == "Describe") && !out.iter().any(|o| o.0 == d.spec.id) {
                out.push((d.spec.id.clone(), d.spec.title.clone(), false));
            }
        }
        out
    }
}

/// View outputs, kept by view id.
pub type ViewOutputs = HashMap<usize, ViewOutput>;
