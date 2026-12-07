//! A pipeline of the Pipeline workspace, run on the active table.

use std::collections::BTreeMap;
use std::sync::Arc;

use garnish_model::PortType;
use kitchen_client::{Caller, Runtime, Source, Target};
use kitchen_contract::{Format, Pipeline, RunRecord, RunStatus};

use super::{KeptResult, TableRef, kept_result, table_format};
use crate::{AnalysisEntry, AppViewModel};

/// A pipeline from the Pipeline workspace, run through the runtime: its `table` sources filled
/// with the active table.
pub struct PipelineJob {
    runtime: Arc<dyn Runtime>,
    caller: Caller,
    pipeline: Pipeline,
    /// Each `table` source's table, as a run reads it (its file found off the UI thread).
    tables: BTreeMap<String, (TableRef, kitchen_contract::Type)>,
    table_name: String,
    /// Open the result of this output in the runtime (a Figure node's table: it draws it).
    open_output: Option<String>,
}

/// What a pipeline run gave back: each output's table (or why not), and its record.
pub struct PipelineOutcome {
    /// Per output of the pipeline: its table, or why there is none.
    pub outputs: Vec<(String, Result<KeptResult, String>)>,
    /// The run's record.
    pub record: Option<RunRecord>,
    /// Why the run did not run or failed.
    pub error: Option<String>,
    table_name: String,
    /// The output asked to be opened, as the runtime's table ([`PipelineJob::open_output`]).
    pub opened: Option<Result<String, String>>,
}

impl PipelineOutcome {
    /// One line on output `name`'s result: a test's statistic and p-value, else its size.
    pub fn line(&self, name: &str) -> Option<String> {
        self.outputs.iter().find(|(n, _)| n == name).map(|(_, t)| match t {
            Ok(t) => t.line.clone(),
            Err(e) => e.clone(),
        })
    }
}

impl PipelineJob {
    /// Opens output `name`'s result in the runtime too (its table drawn by a Figure node).
    pub fn open_output(mut self, name: &str) -> Self {
        self.open_output = Some(name.to_string());
        self
    }

    /// Runs and waits (blocking); every output opened in the runtime.
    pub fn run(self) -> PipelineOutcome {
        let table_name = self.table_name.clone();
        let fail = |e: String| PipelineOutcome {
            outputs: Vec::new(),
            record: None,
            error: Some(e),
            table_name: table_name.clone(),
            opened: None,
        };
        let mut filling = BTreeMap::new();
        for (name, (table, ty)) in &self.tables {
            let path = match table.file(self.runtime.as_ref(), &self.caller) {
                Ok(p) => p,
                Err(e) => return fail(e),
            };
            let format = Format::parse(table_format(&path)).unwrap_or_else(|_| Format("parquet".into()));
            filling.insert(name.clone(), Source::Path { path, ty: ty.clone(), format });
        }
        let run = match self.runtime.run(&self.caller, Target::Pipeline { pipeline: self.pipeline.clone() }, filling) {
            Ok(r) => r,
            Err(e) => return fail(e.to_string()),
        };
        let record = match self.runtime.wait(&self.caller, &run) {
            Ok(r) => r,
            Err(e) => return fail(e.to_string()),
        };
        if let RunStatus::Failed { why } = &record.status {
            return PipelineOutcome {
                outputs: Vec::new(),
                error: Some(why.clone()),
                record: Some(record),
                table_name,
                opened: None,
            };
        }
        let outputs: Vec<(String, Result<KeptResult, String>)> = self
            .pipeline
            .outputs
            .keys()
            .map(|name| {
                let t = match record.outputs.get(name) {
                    Some(id) => kept_result(self.runtime.as_ref(), &self.caller, name, id),
                    None => Err(format!("{name}: no result")),
                };
                (name.clone(), t)
            })
            .collect();
        let opened = self.open_output.as_ref().map(|want| match outputs.iter().find(|(n, _)| n == want) {
            Some((_, Ok(r))) => Ok(r.handle.clone()),
            Some((_, Err(e))) => Err(e.clone()),
            None => Err(format!("{want}: no result")),
        });
        PipelineOutcome { outputs, record: Some(record), error: None, table_name, opened }
    }
}

impl AppViewModel {
    /// The job that runs `pipeline` (from the Pipeline workspace), its `table` sources filled
    /// with the active table, or why it cannot run.
    pub fn pipeline_run_job(&mut self, pipeline: Pipeline) -> Result<PipelineJob, String> {
        if pipeline.outputs.is_empty() {
            return Err("Nothing to keep: write a result (the node's Write button) to run the pipeline.".into());
        }
        let mut tables = BTreeMap::new();
        for (name, ty) in &pipeline.sources {
            if ty.as_str() != PortType::Table.contract().as_str() {
                return Err(format!("{name}: garnish fills only table sources"));
            }
            // A pipeline that curates reads the table as it was before Explore's steps
            let curates = pipeline.nodes.values().any(|n| n.op.as_str() == "garnish:curate");
            let table = if curates { self.raw_table_ref()? } else { self.table_ref()? };
            tables.insert(name.clone(), (table, ty.clone()));
        }
        let table_name = self.active_table.as_ref().map(|t| t.name.clone()).unwrap_or_default();
        self.status = format!("Running the pipeline ({} steps)…", pipeline.nodes.len());
        Ok(PipelineJob {
            runtime: self.runtime.clone(),
            caller: self.caller.clone(),
            pipeline,
            tables,
            table_name,
            open_output: None,
        })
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
                        headline: t.line.clone(),
                        grid: Some(t.grid.clone()),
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
