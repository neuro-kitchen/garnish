//! Garnish on kitchen's shared runtime (`kitchen-contract`, `kitchen-scripts`, `kitchen-store`,
//! `kitchen-client`):
//!
//! - [`scripts`]: discovers `.garnish/ops/*.py` and `*.rs` script ops (`@garnish.op` / `@kitchen.op`).
//! - [`catalog`]: merges built-in ops from `garnish-operations` with discovered scripts.
//! - [`GarnishRunner`]: implements [`kitchen_client::Runner`] for running single ops and checked
//!   pipelines over tables, writing Parquet / SVG outputs into the run's directory.
//! - [`local`]: opens an in-process [`kitchen_client::Local`] runtime backed by `.garnish/`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use garnish_core::compute::ComputeTarget;
use garnish_formats::{describe_table, discover_tables, load_table, save_table, table_format};
use garnish_model::{APP, PortType};
use garnish_operations::{OpOutput, execute, specs};
use kitchen_client::{Cancel, Job, Local, Produced, Runner, RuntimeError, SourceEntry, Target};
use kitchen_contract::{Catalog, Type};
use kitchen_scripts::{Options, Script};

/// Subfolder inside `.garnish/` holding user and agent script ops.
pub const OPS_DIR: &str = "ops";

/// How `kitchen-scripts` reads garnish scripts (`@garnish.op` or `@kitchen.op`).
pub fn script_options() -> Options {
    let types: Vec<&str> = PortType::ALL.iter().map(|p| p.name()).collect();
    Options::new(APP, &types, PortType::Table.name())
}

/// Discovers script ops in `<folder>/.garnish/ops/`.
pub fn scripts(folder: &Path) -> Vec<Script> {
    let dir = folder.join(format!(".{APP}")).join(OPS_DIR);
    let Ok(entries) = std::fs::read_dir(&dir) else { return Vec::new() };
    let mut paths: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("py" | "rs")))
        .collect();
    paths.sort();
    let opts = script_options();
    paths.iter().filter_map(|p| Script::read(p, &opts).ok()).collect()
}

/// Garnish's built-in ops + `scripts` as one `kitchen-contract::Catalog`.
pub fn catalog(scripts: &[Script]) -> (Catalog, Vec<String>) {
    let mut c = Catalog::new(PortType::ALL.iter().map(|p| p.contract()).collect::<Vec<Type>>());
    let mut problems = Vec::new();
    for s in specs() {
        if let Err(e) = c.add(s) {
            problems.push(e);
        }
    }
    for s in scripts {
        match s.spec() {
            Some(spec) => {
                if let Err(e) = c.add(spec) {
                    problems.push(format!("{}: {e}", s.path.display()));
                }
            }
            None => problems.push(format!("{}: {}", s.path.display(), s.problems.join("; "))),
        }
    }
    (c, problems)
}

/// Garnish's [`Runner`] for `kitchen-client::Local`: executes built-in ops and pipelines over
/// tables (one whole-table piece per node).
pub struct GarnishRunner {
    target: ComputeTarget,
}

impl GarnishRunner {
    pub fn new(target: ComputeTarget) -> Self {
        Self { target }
    }

    fn write_output(out_dir: &Path, port: &str, output: OpOutput) -> Result<Produced, String> {
        match output {
            OpOutput::Table(table) => {
                let path = out_dir.join(format!("{port}.parquet"));
                save_table(&table, &path)?;
                Ok(Produced {
                    name: port.to_string(),
                    path,
                    ty: PortType::Table.contract(),
                    format: PortType::Table.default_format(),
                })
            }
            OpOutput::Figure { svg, .. } => {
                let path = out_dir.join(format!("{port}.svg"));
                std::fs::write(&path, svg).map_err(|e| format!("{}: {e}", path.display()))?;
                Ok(Produced {
                    name: port.to_string(),
                    path,
                    ty: PortType::Figure.contract(),
                    format: PortType::Figure.default_format(),
                })
            }
        }
    }
}

impl Runner for GarnishRunner {
    fn run(&self, job: &Job, cancel: &Cancel, progress: &mut dyn FnMut(usize, usize)) -> Result<Vec<Produced>, String> {
        if cancel.is_cancelled() {
            return Err("cancelled".into());
        }
        match &job.target {
            Target::Op { op: op_id, .. } => {
                let input_path = job
                    .inputs
                    .get("table")
                    .or_else(|| job.inputs.values().next())
                    .ok_or_else(|| format!("{op_id}: missing input table"))?;
                let table = load_table(input_path)?;
                progress(0, 1);
                let out = execute(op_id, &job.params, &table, self.target)?;
                progress(1, 1);
                Ok(vec![Self::write_output(&job.out_dir, "result", out)?])
            }
            Target::Pipeline { pipeline } => {
                let (cat, _) = catalog(&[]);
                let plan = pipeline
                    .check(&cat)
                    .map_err(|probs| probs.into_iter().map(|p| p.to_string()).collect::<Vec<_>>().join("; "))?;
                let total = plan.order.len().max(1);
                let mut tables: BTreeMap<String, garnish_core::Table> = BTreeMap::new();
                for (name, path) in &job.inputs {
                    tables.insert(name.clone(), load_table(path)?);
                }
                let mut figures: BTreeMap<String, (String, String)> = BTreeMap::new();

                for (step, node_id) in plan.order.iter().enumerate() {
                    if cancel.is_cancelled() {
                        return Err("cancelled".into());
                    }
                    let node = pipeline
                        .nodes
                        .get(node_id)
                        .ok_or_else(|| format!("missing node `{node_id}`"))?;
                    // Find incoming table from edges (Edge(from, to))
                    let src_key = pipeline
                        .edges
                        .iter()
                        .find(|e| e.1.node == *node_id)
                        .map(|e| e.0.node.clone())
                        .or_else(|| job.inputs.keys().next().cloned())
                        .ok_or_else(|| format!("node `{node_id}` has no input table"))?;
                    let input_table = tables
                        .get(&src_key)
                        .ok_or_else(|| format!("node `{node_id}`: upstream `{src_key}` is not a table"))?;
                    let out = execute(&node.op, &node.params, input_table, self.target)?;
                    match out {
                        OpOutput::Table(t) => {
                            tables.insert(node_id.clone(), t);
                        }
                        OpOutput::Figure { svg, spec_json } => {
                            figures.insert(node_id.clone(), (svg, spec_json));
                        }
                    }
                    progress(step + 1, total);
                }

                let mut produced = Vec::new();
                for (out_name, ep) in &pipeline.outputs {
                    if let Some(t) = tables.remove(&ep.node) {
                        produced.push(Self::write_output(&job.out_dir, out_name, OpOutput::Table(t))?);
                    } else if let Some((svg, spec_json)) = figures.remove(&ep.node) {
                        produced.push(Self::write_output(&job.out_dir, out_name, OpOutput::Figure { svg, spec_json })?);
                    }
                }
                Ok(produced)
            }
        }
    }

    fn sources(&self, folder: &Path) -> Result<Vec<SourceEntry>, RuntimeError> {
        let paths = discover_tables(folder);
        Ok(paths
            .into_iter()
            .filter_map(|p| {
                let rel = p.strip_prefix(folder).ok()?.to_path_buf();
                Some(SourceEntry {
                    path: rel.display().to_string(),
                    ty: PortType::Table.contract(),
                    format: table_format(&p),
                })
            })
            .collect())
    }

    fn describe(&self, path: &Path) -> Result<serde_json::Value, RuntimeError> {
        describe_table(path).map_err(RuntimeError::Invalid)
    }
}

/// Opens an in-process [`Local`] runtime for `folder` (`.garnish/` store + discovered script ops).
pub fn local(folder: &Path, target: ComputeTarget, workers: usize) -> Result<Local, RuntimeError> {
    let found = scripts(folder);
    let (cat, _) = catalog(&found);
    Local::new(APP, cat, folder, Arc::new(GarnishRunner::new(target)), workers)
}
