//! Work that takes time, as jobs the views run off the UI thread: opening a table, a statistic
//! and a pipeline. Each is made on the UI thread from the view-model's state (cheap: it names the
//! table file, the op and its parameters), runs anywhere ([`Send`], blocking), and its outcome is
//! taken back on the UI thread ([`AppViewModel::take_open`], [`AppViewModel::take_runs`]).
//!
//! Statistics and pipelines run through garnish's runtime (`garnish-runtime`: kitchen's), so each
//! leaves a run record in `.garnish/`, and an identical run reuses its result. The same op ids an
//! agent or a script uses (`garnish:anova`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use garnish_core::Table;
use garnish_model::PortType;
use kitchen_client::{Caller, Runtime, Source, Target};
use kitchen_contract::{Endpoint, Format, Node, ParamValue, Pipeline, RunRecord, RunStatus};

use crate::{AnalysisEntry, AppViewModel, ExampleKind, LoadedTable, StatOp, TableGrid};

impl StatOp {
    /// Its op in garnish's runtime.
    pub fn op_id(self) -> &'static str {
        match self {
            StatOp::WelchAnova => "garnish:welch_anova",
            StatOp::Describe => "garnish:describe",
            StatOp::PairwiseWelch => "garnish:pairwise",
            StatOp::OneWayAnova => "garnish:anova",
            StatOp::KruskalWallis => "garnish:kruskal",
            StatOp::ShapiroWilk => "garnish:shapiro_wilk",
            StatOp::TukeyHsd => "garnish:tukey_hsd",
        }
    }

    /// Whether it compares groups (it needs a grouping column).
    pub fn needs_groups(self) -> bool {
        !matches!(self, StatOp::Describe | StatOp::ShapiroWilk)
    }
}

/// Reading a table file.
pub struct OpenJob {
    pub path: PathBuf,
}

impl OpenJob {
    /// The table (blocking).
    pub fn run(self) -> Result<LoadedTable, String> {
        let name = self
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| self.path.display().to_string());
        let table = garnish_io::read_table(&self.path).map_err(|e| format!("{name}: {e}"))?;
        Ok(LoadedTable::from_table(name, Some(self.path), false, table))
    }
}

/// One or more statistics on a table, run through the runtime: one pipeline (a node per
/// statistic, each reading the table), so one run record holds them all.
pub struct RunJob {
    runtime: Arc<dyn Runtime>,
    caller: Caller,
    table: PathBuf,
    table_name: String,
    value: String,
    by: Option<String>,
    ops: Vec<StatOp>,
}

/// What a run gave back: a result per statistic (in the order asked), and its record.
pub struct RunOutcome {
    pub entries: Vec<Result<AnalysisEntry, String>>,
    pub record: Option<RunRecord>,
}

impl RunJob {
    /// The pipeline it runs: the table as source `table`, node `s<i>` per statistic, each an
    /// output of the pipeline.
    pub fn pipeline(&self) -> Pipeline {
        let mut g = Pipeline::new(garnish_model::APP);
        g.sources.insert("table".into(), PortType::Table.contract());
        for (i, op) in self.ops.iter().enumerate() {
            let id = format!("s{i}");
            let mut node = Node::new(op.op_id()).with("value", ParamValue::Text(self.value.clone()));
            if op.needs_groups() {
                node = node.with("by", ParamValue::Text(self.by.clone().unwrap_or_default()));
            }
            g.nodes.insert(id.clone(), node);
            g.connect(Endpoint::source("table"), Endpoint::port(id.clone(), "table"));
            g.outputs.insert(id.clone(), Endpoint::port(id, "result"));
        }
        g
    }

    /// Runs and waits (blocking); each statistic's result table, read back from the store.
    pub fn run(self) -> RunOutcome {
        let fail = |e: String, n: usize| RunOutcome { entries: (0..n).map(|_| Err(e.clone())).collect(), record: None };
        let n = self.ops.len();
        let format = Format::parse(table_format(&self.table)).unwrap_or_else(|_| Format("parquet".into()));
        let filling = BTreeMap::from([(
            "table".to_string(),
            Source::Path { path: self.table.clone(), ty: PortType::Table.contract(), format },
        )]);
        let run = match self.runtime.run(&self.caller, Target::Pipeline { pipeline: self.pipeline() }, filling) {
            Ok(run) => run,
            Err(e) => return fail(e.to_string(), n),
        };
        let record = match self.runtime.wait(&self.caller, &run) {
            Ok(r) => r,
            Err(e) => return fail(e.to_string(), n),
        };
        if let RunStatus::Failed { why } = &record.status {
            return RunOutcome { entries: (0..n).map(|_| Err(why.clone())).collect(), record: Some(record) };
        }
        let entries = self
            .ops
            .iter()
            .enumerate()
            .map(|(i, op)| {
                let id = record.outputs.get(&format!("s{i}")).ok_or_else(|| format!("{}: no result", op.label()))?;
                let bytes = self.runtime.read(&self.caller, id).map_err(|e| e.to_string())?;
                let table = parquet_table(&bytes)?;
                Ok(AnalysisEntry {
                    title: format!(
                        "{} (`{}`{})",
                        op.label(),
                        self.value,
                        self.by
                            .as_deref()
                            .filter(|_| op.needs_groups())
                            .map(|b| format!(" by `{b}`"))
                            .unwrap_or_default()
                    ),
                    table_name: self.table_name.clone(),
                    headline: headline(*op, &table),
                    grid: Some(TableGrid::from_table(&table, 50)),
                })
            })
            .collect();
        RunOutcome { entries, record: Some(record) }
    }
}

/// The format name of a table file, by its extension.
fn table_format(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("csv") => "csv",
        Some("tsv") => "tsv",
        Some("arrow" | "ipc" | "feather") => "arrow-ipc",
        Some("json") => "json",
        Some("ndjson") => "ndjson",
        Some("zarr") => "zarr",
        _ => "parquet",
    }
}

/// A Parquet result's table (written to a scratch file: the reader takes paths).
pub(crate) fn parquet_table(bytes: &[u8]) -> Result<Table, String> {
    let dir = std::env::temp_dir().join(format!("garnish-result-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{:016x}.parquet", fxhash(bytes)));
    std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    let t = garnish_io::read_table(&path).map_err(|e| e.to_string());
    let _ = std::fs::remove_file(&path);
    t
}

fn fxhash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01b3))
}

/// One line for a result: a test's statistic and p-value when the table has them, else its size.
fn headline(op: StatOp, table: &Table) -> String {
    let first = |col: &str| table.values(col).ok().and_then(|v| v.into_iter().flatten().next());
    match (first("p_value"), first("statistic")) {
        (Some(p), Some(stat)) => {
            let p = if p < 0.0001 { "p < 0.0001".to_string() } else { format!("p = {p:.4}") };
            format!("{}: statistic {stat:.3}, {p}", op.label())
        }
        _ => format!("{}: {} row(s)", op.label(), table.height()),
    }
}

impl AppViewModel {
    /// The job that opens `path` (the view runs it, then [`Self::take_open`]).
    pub fn open_job(&mut self, path: PathBuf) -> OpenJob {
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.status = format!("Opening {name}…");
        OpenJob { path }
    }

    /// Takes an opened table (or why it did not open).
    pub fn take_open(&mut self, opened: Result<LoadedTable, String>) {
        match opened {
            Ok(loaded) => {
                if let Some(p) = &loaded.path
                    && !self.opened_paths.contains(p)
                {
                    self.opened_paths.insert(0, p.clone());
                }
                self.status = format!("Opened {}", loaded.name);
                self.error = None;
                self.set_loaded_table(loaded, None);
            }
            Err(e) => {
                self.status = "Could not open the table".into();
                self.error = Some(e);
            }
        }
    }

    /// The job that runs `ops` on the active table through the runtime, or why it cannot run.
    pub fn run_job(&mut self, ops: Vec<StatOp>) -> Result<RunJob, String> {
        let loaded = self.active_table.as_ref().ok_or("Open a table first before running statistics.")?;
        let value = self.selected_value_col.clone().ok_or("Select a numeric value column first.")?;
        let by = self.selected_group_col.clone();
        if let Some(op) = ops.iter().find(|o| o.needs_groups()) {
            if by.is_none() {
                return Err(format!("{} requires a grouping column.", op.label()));
            }
        }
        let table = self.table_file()?;
        self.status = format!("Running {}…", ops.iter().map(|o| o.label()).collect::<Vec<_>>().join(", "));
        Ok(RunJob {
            runtime: self.runtime.clone(),
            caller: self.caller.clone(),
            table,
            table_name: loaded.name.clone(),
            value,
            by,
            ops,
        })
    }

    /// Takes a run's outcome: each result into Analyses (newest first), the record into the runs,
    /// and the pipeline's steps their headlines.
    pub fn take_runs(&mut self, outcome: RunOutcome, steps: bool) {
        let mut problems = Vec::new();
        for (i, entry) in outcome.entries.into_iter().enumerate() {
            match entry {
                Ok(e) => {
                    if steps && let Some(step) = self.pipeline.get_mut(i) {
                        step.last_headline = Some(e.headline.clone());
                    }
                    self.status = e.headline.clone();
                    self.analyses.insert(0, e);
                }
                Err(why) => problems.push(why),
            }
        }
        if let Some(r) = outcome.record {
            self.runs.insert(0, r);
        }
        self.error = (!problems.is_empty()).then(|| problems.join("; "));
        if steps && problems.is_empty() {
            self.status = format!("Pipeline completed ({} steps)", self.pipeline.len());
        }
    }

    /// The active table as a file the runtime reads: its own file, or (an example, a table
    /// curated in Explore) a Parquet copy in `.garnish/tables/`.
    fn table_file(&self) -> Result<PathBuf, String> {
        let loaded = self.active_table.as_ref().ok_or("no table open")?;
        if let Some(p) = &loaded.path
            && !loaded.is_example
            && !self.has_active_curation()
        {
            return Ok(p.clone());
        }
        let dir = self.workspace.join(".garnish").join("tables");
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let safe: String = loaded.name.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        let path = if self.has_active_curation() {
            dir.join(format!("{safe}_curated_{}.parquet", loaded.id))
        } else {
            dir.join(format!("{safe}.parquet"))
        };
        garnish_io::write_table(&loaded.table, &path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(path)
    }

    /// The job running the pipeline's steps on the active table.
    pub fn pipeline_job(&mut self) -> Result<RunJob, String> {
        if self.pipeline.is_empty() {
            return Err("Add a step to the pipeline first.".into());
        }
        let ops: Vec<StatOp> = self.pipeline.iter().map(|s| s.op).collect();
        self.run_job(ops)
    }

    /// Loads one of the bundled datasets (in memory; no job: it is made, not read).
    pub fn open_example(&mut self, kind: ExampleKind) {
        self.load_example(kind);
    }
}

/// A pipeline from the Pipeline workspace, run through the runtime: its `table` sources filled
/// with the active table.
pub struct PipelineJob {
    runtime: Arc<dyn Runtime>,
    caller: Caller,
    pipeline: Pipeline,
    filling: BTreeMap<String, Source>,
    table_name: String,
}

/// What a pipeline run gave back: each output's table (or why not), and its record.
pub struct PipelineOutcome {
    /// Per output of the pipeline: its table, or why there is none.
    pub outputs: Vec<(String, Result<Table, String>)>,
    /// The run's record.
    pub record: Option<RunRecord>,
    /// Why the run did not run or failed.
    pub error: Option<String>,
    table_name: String,
}

impl PipelineOutcome {
    /// One line on output `name`'s result: a test's statistic and p-value, else its size.
    pub fn line(&self, name: &str) -> Option<String> {
        self.outputs.iter().find(|(n, _)| n == name).map(|(_, t)| match t {
            Ok(t) => table_line(t),
            Err(e) => e.clone(),
        })
    }
}

/// The table without the columns that are empty everywhere (missing numbers, empty text): what a
/// test does not report.
pub fn without_empty_columns(table: &Table) -> Table {
    let keep: Vec<String> = table
        .names()
        .into_iter()
        .filter(|c| if table.is_numeric(c) { table.values(c).map(|v| v.iter().any(Option::is_some)).unwrap_or(true) } else { table.labels(c).map(|v| v.iter().any(|s| !s.is_empty())).unwrap_or(true) })
        .collect();
    let cols: Vec<(String, garnish_core::ColumnData)> = keep
        .iter()
        .map(|c| {
            let d = if table.is_numeric(c) {
                garnish_core::ColumnData::F64(table.values(c).unwrap_or_default().into_iter().map(|v| v.unwrap_or(f64::NAN)).collect())
            } else {
                garnish_core::ColumnData::Text(table.labels(c).unwrap_or_default())
            };
            (c.clone(), d)
        })
        .collect();
    Table::from_columns(cols.iter().map(|(n, d)| (n.as_str(), d.clone())).collect()).unwrap_or_else(|_| table.clone())
}

/// A result table in one line.
pub fn table_line(table: &Table) -> String {
    let first = |col: &str| table.values(col).ok().and_then(|v| v.into_iter().flatten().next());
    match (first("p_value"), first("statistic")) {
        (Some(p), Some(stat)) => {
            let p = if p < 0.0001 { "p < 0.0001".to_string() } else { format!("p = {p:.4}") };
            format!("statistic {stat:.3}, {p}")
        }
        _ => format!("{} rows · {} columns", table.height(), table.names().len()),
    }
}

impl PipelineJob {
    /// Runs and waits (blocking); every output read back from the store.
    pub fn run(self) -> PipelineOutcome {
        let table_name = self.table_name.clone();
        let fail = |e: String| PipelineOutcome {
            outputs: Vec::new(),
            record: None,
            error: Some(e),
            table_name: table_name.clone(),
        };
        let run =
            match self.runtime.run(&self.caller, Target::Pipeline { pipeline: self.pipeline.clone() }, self.filling) {
                Ok(r) => r,
                Err(e) => return fail(e.to_string()),
            };
        let record = match self.runtime.wait(&self.caller, &run) {
            Ok(r) => r,
            Err(e) => return fail(e.to_string()),
        };
        if let RunStatus::Failed { why } = &record.status {
            return PipelineOutcome { outputs: Vec::new(), error: Some(why.clone()), record: Some(record), table_name };
        }
        let outputs = self
            .pipeline
            .outputs
            .keys()
            .map(|name| {
                let t = record
                    .outputs
                    .get(name)
                    .ok_or_else(|| format!("{name}: no result"))
                    .and_then(|id| self.runtime.read(&self.caller, id).map_err(|e| e.to_string()))
                    .and_then(|bytes| {
                        parquet_table(&bytes).map_err(|_| format!("{name}: a figure or a file, not a table"))
                    });
                (name.clone(), t)
            })
            .collect();
        PipelineOutcome { outputs, record: Some(record), error: None, table_name }
    }
}

impl AppViewModel {
    /// The job that runs `pipeline` (from the Pipeline workspace), its `table` sources filled
    /// with the active table, or why it cannot run.
    pub fn pipeline_run_job(&mut self, pipeline: Pipeline) -> Result<PipelineJob, String> {
        if pipeline.outputs.is_empty() {
            return Err("Nothing to keep: write a result (the node's Write button) to run the pipeline.".into());
        }
        let mut filling = BTreeMap::new();
        for (name, ty) in &pipeline.sources {
            if ty.as_str() != PortType::Table.contract().as_str() {
                return Err(format!("{name}: garnish fills only table sources"));
            }
            let path = self.table_file()?;
            let format = Format::parse(table_format(&path)).unwrap_or_else(|_| Format("parquet".into()));
            filling.insert(name.clone(), Source::Path { path, ty: ty.clone(), format });
        }
        let table_name = self.active_table.as_ref().map(|t| t.name.clone()).unwrap_or_default();
        self.status = format!("Running the pipeline ({} steps)…", pipeline.nodes.len());
        Ok(PipelineJob { runtime: self.runtime.clone(), caller: self.caller.clone(), pipeline, filling, table_name })
    }

    /// Takes a pipeline run: each output table into Analyses, the record into the runs.
    pub fn take_pipeline(&mut self, outcome: &PipelineOutcome) {
        if let Some(r) = &outcome.record {
            self.runs.insert(0, r.clone());
        }
        if let Some(e) = &outcome.error {
            self.error = Some(e.clone());
            self.status = "The pipeline failed".into();
            return;
        }
        for (name, t) in &outcome.outputs {
            if let Ok(t) = t {
                self.analyses.insert(
                    0,
                    AnalysisEntry {
                        title: format!("Pipeline · {name}"),
                        table_name: outcome.table_name.clone(),
                        headline: table_line(t),
                        grid: Some(TableGrid::from_table(t, 50)),
                    },
                );
            }
        }
        self.error = None;
        self.status = format!("Pipeline finished: {} result(s)", outcome.outputs.len());
    }

    /// The operations as a kitchen catalog (the Pipeline workspace draws its nodes from it).
    pub fn catalog(&self) -> kitchen_contract::Catalog {
        let mut types: Vec<kitchen_contract::Type> = Vec::new();
        for op in &self.ops {
            for p in op.inputs.iter().chain(op.outputs.iter()) {
                if !types.contains(&p.ty) {
                    types.push(p.ty.clone());
                }
            }
        }
        let mut c = kitchen_contract::Catalog::new(types);
        for op in &self.ops {
            let _ = c.add(op.clone());
        }
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Statistics screen's and the Pipeline's path: an example table, two statistics as one
    /// pipeline through garnish's runtime, a record in `.garnish/`, both result tables back.
    #[test]
    fn statistics_run_through_the_runtime_and_are_recorded() {
        let dir = std::env::temp_dir().join(format!("garnish-vm-run-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let target = garnish_core::compute::ComputeTarget::Cpu;
        let runtime: Arc<dyn Runtime> = Arc::new(garnish_runtime::local(&dir, target, 1).unwrap());
        let mut vm = AppViewModel::new(runtime, dir.clone(), "cpu");
        vm.load_example(ExampleKind::Iris);
        assert!(vm.selected_value_col.is_some() && vm.selected_group_col.is_some(), "a value and a group are chosen");
        let job = vm.run_job(vec![StatOp::Describe, StatOp::OneWayAnova]).unwrap();
        assert_eq!(job.pipeline().nodes.len(), 2);
        let outcome = job.run();
        assert!(
            outcome.entries.iter().all(Result::is_ok),
            "{:?}",
            outcome.entries.iter().filter_map(|e| e.as_ref().err()).collect::<Vec<_>>()
        );
        vm.take_runs(outcome, false);
        assert_eq!(vm.analyses.len(), 2);
        assert!(
            vm.analyses.iter().any(|a| a.headline.contains("p")),
            "{:?}",
            vm.analyses.iter().map(|a| &a.headline).collect::<Vec<_>>()
        );
        assert_eq!(vm.runs.len(), 1, "one run record for the two");
        assert!(dir.join(".garnish/runs").is_dir());
        // A statistic that needs groups says so when there are none
        vm.selected_group_col = None;
        assert!(vm.run_job(vec![StatOp::TukeyHsd]).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
