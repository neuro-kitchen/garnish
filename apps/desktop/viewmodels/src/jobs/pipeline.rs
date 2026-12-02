//! A pipeline of the Pipeline workspace, run on the active table.

use std::collections::BTreeMap;
use std::sync::Arc;

use garnish_core::Table;
use garnish_model::PortType;
use kitchen_client::{Caller, Runtime, Source, Target};
use kitchen_contract::{Format, Pipeline, RunRecord, RunStatus};

use super::{parquet_table, table_format};
use crate::{AnalysisEntry, AppViewModel, TableGrid};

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
            // A pipeline that curates reads the table as it was before Explore's steps
            let curates = pipeline.nodes.values().any(|n| n.op.as_str() == "garnish:curate");
            let path = if curates { self.raw_table_file()? } else { self.table_file()? };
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
