//! The quick statistics: each an op of the runtime, run together as one pipeline.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use garnish_core::Table;
use garnish_model::PortType;
use kitchen_client::{Caller, Runtime, Source, Target};
use kitchen_contract::{Endpoint, Format, Node, ParamValue, Pipeline, RunRecord, RunStatus};

use super::{parquet_table, table_format};
use crate::{AnalysisEntry, AppViewModel, StatOp, TableGrid};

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

    /// The job running the pipeline's steps on the active table.
    pub fn pipeline_job(&mut self) -> Result<RunJob, String> {
        if self.pipeline.is_empty() {
            return Err("Add a step to the pipeline first.".into());
        }
        let ops: Vec<StatOp> = self.pipeline.iter().map(|s| s.op).collect();
        self.run_job(ops)
    }
}
