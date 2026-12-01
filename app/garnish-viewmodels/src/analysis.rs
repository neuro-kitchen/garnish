//! Statistics is analysis first: a person picks the analysis (an op), then what it compares (its
//! inputs by role: the dependent variable, the factor, x and y, …), then its options; its plots
//! follow from it (an ANOVA draws box, violin, strip or bar plots of its inputs; a regression a
//! scatter). The plots are Statistics views pointing at the analysis, kept in step with its
//! inputs. The analysis runs through garnish's runtime and leaves a run record.

use std::collections::BTreeMap;
use std::sync::Arc;

use garnish_core::Table;
use garnish_model::PortType;
use garnish_operations::roles::{self, ColumnKind};
use kitchen_client::{Caller, Runtime, Source, Target};
use kitchen_contract::{Endpoint, Format, Node, Pipeline, RunRecord, RunStatus};

use crate::session::{AnalysisDoc, StatPlotKind, StatViewDoc};
use crate::{AnalysisEntry, AppViewModel, TableGrid};

/// Op `op`'s title.
pub fn op_title(op: &str) -> String {
    garnish_operations::defs().into_iter().find(|d| d.spec.id == op).map(|d| d.spec.title).unwrap_or_else(|| op.to_string())
}

/// Op `op`'s options: its parameters that are not inputs.
pub fn op_options(op: &str) -> Vec<kitchen_contract::ParamSpec> {
    let ins: Vec<&str> = roles::inputs(op).iter().map(|r| r.param).collect();
    garnish_operations::defs().into_iter().find(|d| d.spec.id == op).map(|d| d.spec.params.into_iter().filter(|p| !ins.contains(&p.name.as_str())).collect()).unwrap_or_default()
}

/// A plot name of [`roles::plots`] as a plot kind.
pub fn plot_kind(name: &str) -> Option<StatPlotKind> {
    Some(match name {
        "box" => StatPlotKind::Box,
        "violin" => StatPlotKind::Violin,
        "strip" | "beeswarm" => StatPlotKind::Beeswarm,
        "bar" => StatPlotKind::Bar,
        "histogram" => StatPlotKind::Histogram,
        "density" => StatPlotKind::Density,
        "ridgeline" => StatPlotKind::Ridgeline,
        "qq" => StatPlotKind::Qq,
        "scatter" => StatPlotKind::Scatter,
        "heatmap" => StatPlotKind::Heatmap,
        "correlogram" => StatPlotKind::Correlogram,
        "bubble" => StatPlotKind::Bubble,
        "line" => StatPlotKind::Line,
        "area" => StatPlotKind::Area,
        _ => return None,
    })
}

/// The plots op `op` can be drawn with.
pub fn plot_kinds(op: &str) -> Vec<StatPlotKind> {
    roles::plots(op).into_iter().filter_map(plot_kind).collect()
}

/// A plot's mapping from its analysis: what it compares becomes what it draws.
fn map_plot(a: &AnalysisDoc, v: &mut StatViewDoc) {
    let get = |k: &str| a.inputs.get(k).filter(|s| !s.is_empty()).cloned();
    let list = |k: &str| get(k).map(|s| s.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect::<Vec<_>>()).unwrap_or_default();
    let id = a.op.trim_start_matches("garnish:");
    v.test_id = String::new();
    v.transforms.clear();
    match id {
        "pca" | "ppca" | "ica" => {
            let prefix = match id {
                "pca" => "PC",
                "ppca" => "PPC",
                _ => "IC",
            };
            v.columns = list("columns");
            v.transforms = vec![a.op.clone()];
            v.x = Some(format!("{prefix}1"));
            v.y = Some(format!("{prefix}2"));
            v.groups = None;
            v.step_params.insert(a.op.clone(), a.options.clone());
        }
        "kmeans" | "emeans" | "gmm" | "hdbscan" | "density_peaks" | "kde_merge" => {
            let cols = list("columns");
            v.x = cols.first().cloned();
            v.y = cols.get(1).cloned().or_else(|| cols.first().cloned());
            v.columns = cols;
            v.transforms = vec![a.op.clone()];
            v.color_by = Some("cluster".into());
            v.groups = None;
            v.step_params.insert(a.op.clone(), a.options.clone());
        }
        "ttest_paired" | "wilcoxon" | "correlation" | "linear_regression" | "poly_fit" | "curve_fit" => {
            v.x = get("x");
            v.y = get("y");
            v.groups = None;
        }
        _ => {
            v.y = get("value");
            let g = get("by").or_else(|| get("a")).or_else(|| get("condition"));
            v.groups = g.clone();
            v.color_by = g;
            v.x = None;
        }
    }
}

impl AppViewModel {
    /// The columns an input of `kind` may take (with their numeric flag already known).
    pub fn eligible_columns(&self, kind: ColumnKind) -> Vec<String> {
        let Some(t) = self.active_table.as_ref() else { return Vec::new() };
        let levels = |c: &str| t.table.labels(c).map(|l| l.into_iter().collect::<std::collections::BTreeSet<_>>().len()).unwrap_or(0);
        t.columns
            .iter()
            .filter(|c| match kind {
                ColumnKind::Numeric | ColumnKind::NumericList => c.is_numeric,
                ColumnKind::Categorical => !c.is_numeric,
                ColumnKind::TwoLevels => !c.is_numeric && levels(&c.name) == 2,
                ColumnKind::Any => true,
            })
            .map(|c| c.name.clone())
            .collect()
    }

    /// A first guess for an input of `kind` (the chosen measure, the chosen grouping, …).
    fn guess(&self, kind: ColumnKind, taken: &[String]) -> String {
        let pool = self.eligible_columns(kind);
        let free = |c: &&String| !taken.contains(c);
        match kind {
            ColumnKind::NumericList => pool.join(", "),
            ColumnKind::Numeric => self.selected_value_col.clone().filter(|c| pool.contains(c) && !taken.contains(c)).or_else(|| pool.iter().find(free).cloned()).unwrap_or_default(),
            ColumnKind::Categorical | ColumnKind::TwoLevels => self.selected_group_col.clone().filter(|c| pool.contains(c) && !taken.contains(c)).or_else(|| pool.iter().find(free).cloned()).unwrap_or_default(),
            ColumnKind::Any => pool.iter().find(free).cloned().unwrap_or_default(),
        }
    }

    /// Fills the inputs `a`'s op needs that are empty, with first guesses.
    fn fill_inputs(&self, a: &mut AnalysisDoc) {
        let mut taken: Vec<String> = a.inputs.values().cloned().collect();
        for r in roles::inputs(&a.op) {
            if a.inputs.get(r.param).is_some_and(|v| !v.is_empty()) || r.optional {
                continue;
            }
            let g = self.guess(r.kind, &taken);
            taken.push(g.clone());
            a.inputs.insert(r.param.to_string(), g);
        }
        // Inputs the op does not take go
        let params: Vec<&str> = roles::inputs(&a.op).iter().map(|r| r.param).collect();
        a.inputs.retain(|k, _| params.contains(&k.as_str()));
    }

    /// Adds an analysis running `op`, its inputs guessed, its first plot made; selects it.
    pub fn new_analysis(&mut self, op: &str) -> usize {
        let id = self.next_analysis_id.max(1);
        self.next_analysis_id = id + 1;
        let mut a = AnalysisDoc { id, op: op.to_string(), inputs: BTreeMap::new(), options: BTreeMap::new(), provider: "garnish".into() };
        self.fill_inputs(&mut a);
        self.session.analyses.push(a);
        self.selected_analysis_id = id;
        self.sync_analysis_plots(id);
        id
    }

    /// The selected analysis.
    pub fn selected_analysis(&self) -> Option<&AnalysisDoc> {
        self.session.analyses.iter().find(|a| a.id == self.selected_analysis_id).or_else(|| self.session.analyses.first())
    }

    /// Changes analysis `id` (its plots follow; its old result no longer matches).
    pub fn edit_analysis(&mut self, id: usize, f: impl FnOnce(&mut AnalysisDoc)) {
        let Some(i) = self.session.analyses.iter().position(|a| a.id == id) else { return };
        let mut a = self.session.analyses[i].clone();
        f(&mut a);
        if a.op != self.session.analyses[i].op {
            a.options.clear();
        }
        self.fill_inputs(&mut a);
        if a != self.session.analyses[i] {
            self.session.analyses[i] = a;
            self.analysis_results.remove(&id);
            self.sync_analysis_plots(id);
        }
    }

    /// Removes analysis `id` and its plots.
    pub fn remove_analysis(&mut self, id: usize) {
        self.session.analyses.retain(|a| a.id != id);
        let plots: Vec<usize> = self.session.views.iter().filter(|v| v.analysis == Some(id)).map(|v| v.id).collect();
        for p in plots {
            self.remove_view(p);
        }
        self.analysis_results.remove(&id);
        if self.selected_analysis_id == id {
            self.selected_analysis_id = self.session.analyses.first().map(|a| a.id).unwrap_or(0);
        }
    }

    /// The plots of analysis `id`.
    pub fn analysis_plots(&self, id: usize) -> Vec<&StatViewDoc> {
        self.session.views.iter().filter(|v| v.analysis == Some(id)).collect()
    }

    /// The plot kinds view `view_id` may switch to: its analysis's, or every kind (a free plot).
    pub fn allowed_plots(&self, view_id: usize) -> Vec<StatPlotKind> {
        let analysis = self.session.views.iter().find(|v| v.id == view_id).and_then(|v| v.analysis);
        match analysis.and_then(|a| self.session.analyses.iter().find(|x| x.id == a)) {
            Some(a) => plot_kinds(&a.op),
            None => StatPlotKind::ALL.to_vec(),
        }
    }

    /// Adds a plot of `kind` to analysis `id` (one of its kinds).
    pub fn add_analysis_plot(&mut self, id: usize, kind: StatPlotKind) {
        let Some(a) = self.session.analyses.iter().find(|a| a.id == id).cloned() else { return };
        if !plot_kinds(&a.op).contains(&kind) {
            return;
        }
        let mut v = self.new_view(kind);
        v.analysis = Some(id);
        map_plot(&a, &mut v);
        self.selected_view_id = v.id;
        self.session.views.push(v);
    }

    /// Keeps analysis `id`'s plots in step with it: at least one, each of a kind it allows, each
    /// drawing its inputs.
    fn sync_analysis_plots(&mut self, id: usize) {
        let Some(a) = self.session.analyses.iter().find(|a| a.id == id).cloned() else { return };
        let kinds = plot_kinds(&a.op);
        let mut has = false;
        for v in self.session.views.iter_mut().filter(|v| v.analysis == Some(id)) {
            if !kinds.contains(&v.kind) {
                if let Some(k) = kinds.first() {
                    v.kind = *k;
                }
            }
            map_plot(&a, v);
            has = true;
        }
        if !has && let Some(k) = kinds.first().copied() {
            let mut v = self.new_view(k);
            v.analysis = Some(id);
            map_plot(&a, &mut v);
            self.session.views.push(v);
        }
        if kinds.is_empty() {
            let gone: Vec<usize> = self.session.views.iter().filter(|v| v.analysis == Some(id)).map(|v| v.id).collect();
            for g in gone {
                self.remove_view(g);
            }
        }
    }

    /// The ops that fit what analysis `a` compares (the guide's picks, best first), with why.
    pub fn analysis_suggestions(&self, a: &AnalysisDoc) -> Vec<(String, String)> {
        use garnish_operations::guide::{Assessment, Mapping, Var, suggest};
        let Some(t) = self.active_table.as_ref() else { return Vec::new() };
        let var = |k: &str| -> Option<Var> {
            let n = a.inputs.get(k).filter(|s| !s.is_empty())?.clone();
            let numeric = t.columns.iter().find(|c| c.name == n).is_some_and(|c| c.is_numeric);
            let levels = if numeric { 0 } else { t.table.labels(&n).map(|l| l.into_iter().collect::<std::collections::BTreeSet<_>>().len()).unwrap_or(0) };
            Some(Var { name: n, numeric, levels })
        };
        let get = |k: &str| a.inputs.get(k).filter(|s| !s.is_empty()).cloned();
        let m = Mapping {
            y: var("value").or_else(|| var("y")),
            x: var("by").or_else(|| var("a")).or_else(|| var("x")).or_else(|| var("condition")),
            second: var("b"),
            pair_by: get("subject"),
            columns: get("columns").map(|s| s.split(',').map(|c| c.trim().to_string()).collect()).unwrap_or_default(),
            survival: get("time").zip(get("event")),
        };
        suggest(&m, &Assessment::default()).into_iter().map(|s| (s.op.to_string(), s.reason)).collect()
    }

    /// The checks on analysis `id`'s data (from its first plot's drawing).
    pub fn analysis_checks(&self, id: usize) -> Vec<crate::session::DataCheckItem> {
        self.analysis_plots(id).first().and_then(|v| self.view_output(v.id)).map(|o| o.checks.clone()).unwrap_or_default()
    }

    /// Analysis `id`'s last result.
    pub fn analysis_result(&self, id: usize) -> Option<&Result<AnalysisEntry, String>> {
        self.analysis_results.get(&id)
    }

    /// The job that runs analysis `id`, or why it cannot run.
    pub fn analysis_job(&mut self, id: usize) -> Result<AnalysisJob, String> {
        let a = self.session.analyses.iter().find(|a| a.id == id).cloned().ok_or("no such analysis")?;
        if !a.ready() {
            let missing: Vec<&str> = roles::inputs(&a.op).iter().filter(|r| !r.optional && a.inputs.get(r.param).is_none_or(|v| v.is_empty())).map(|r| r.label).collect();
            return Err(format!("Choose {} first.", missing.join(", ")));
        }
        let loaded = self.active_table.as_ref().ok_or("Open a table first.")?;
        self.status = format!("Running {}…", a.title());
        Ok(AnalysisJob { runtime: self.runtime.clone(), caller: self.caller.clone(), table: loaded.table.clone(), analysis: a, dir: self.workspace.join(".garnish").join("tables") })
    }

    /// Takes an analysis's result: kept on it, recorded, listed in Analyses.
    pub fn take_analysis(&mut self, id: usize, result: Result<AnalysisEntry, String>, record: Option<RunRecord>) {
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
                self.status = "The analysis failed".into();
                self.error = Some(e.clone());
            }
        }
        self.analysis_results.insert(id, result);
    }
}

/// An analysis run through the runtime on the active table.
pub struct AnalysisJob {
    runtime: Arc<dyn Runtime>,
    caller: Caller,
    table: Table,
    analysis: AnalysisDoc,
    dir: std::path::PathBuf,
}

impl AnalysisJob {
    /// Runs and waits (blocking).
    pub fn run(self) -> (usize, Result<AnalysisEntry, String>, Option<RunRecord>) {
        let id = self.analysis.id;
        let go = || -> Result<(AnalysisEntry, RunRecord), String> {
            std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
            let path = self.dir.join("statistics.parquet");
            garnish_io::write_table(&self.table, &path).map_err(|e| format!("{}: {e}", path.display()))?;
            let def = garnish_operations::defs().into_iter().find(|d| d.spec.id == self.analysis.op).ok_or_else(|| format!("{} is not an operation", self.analysis.op))?;
            let mut node = Node::new(self.analysis.op.clone());
            for (k, v) in self.analysis.params() {
                if def.spec.params.iter().any(|p| p.name == k) {
                    node = node.with(k, v);
                }
            }
            let mut g = Pipeline::new(garnish_model::APP);
            g.sources.insert("table".into(), PortType::Table.contract());
            g.nodes.insert("analysis".into(), node);
            g.connect(Endpoint::source("table"), Endpoint::port("analysis", "table"));
            g.outputs.insert("analysis".into(), Endpoint::port("analysis", "result"));
            let filling = BTreeMap::from([("table".to_string(), Source::Path { path, ty: PortType::Table.contract(), format: Format("parquet".into()) })]);
            let run = self.runtime.run(&self.caller, Target::Pipeline { pipeline: g }, filling).map_err(|e| e.to_string())?;
            let record = self.runtime.wait(&self.caller, &run).map_err(|e| e.to_string())?;
            if let RunStatus::Failed { why } = &record.status {
                return Err(why.clone());
            }
            let rid = record.outputs.get("analysis").ok_or("the analysis gave no result")?;
            let bytes = self.runtime.read(&self.caller, rid).map_err(|e| e.to_string())?;
            let table = crate::jobs::parquet_table(&bytes)?;
            // A table's columns that are all empty (a test that does not report them) are left out
            let entry = AnalysisEntry {
                title: self.analysis.title(),
                table_name: self.analysis.title(),
                headline: crate::jobs::table_line(&table),
                grid: Some(TableGrid::from_table(&crate::jobs::without_empty_columns(&table), 50)),
            };
            Ok((entry, record))
        };
        match go() {
            Ok((e, r)) => (id, Ok(e), Some(r)),
            Err(e) => (id, Err(e), None),
        }
    }
}
