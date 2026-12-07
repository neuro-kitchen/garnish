//! Garnish on kitchen's shared runtime (`kitchen-contract`, `kitchen-scripts`, `kitchen-store`,
//! `kitchen-client`):
//!
//! - [`scripts`]: discovers `.garnish/ops/*.py` and `*.rs` script ops (`@garnish.op` / `@kitchen.op`).
//! - `node`: runs one op: built in, a Figure from its settings, or a script's (`script`).
//! - [`catalog`]: merges built-in ops from `garnish-operations` with discovered scripts.
//! - [`GarnishRunner`]: implements [`kitchen_client::Runner`] for running single ops and checked
//!   pipelines over tables, writing Parquet / SVG outputs into the run's directory.
//! - [`local`]: opens an in-process [`kitchen_client::Local`] runtime backed by `.garnish/`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use garnish_core::compute::ComputeTarget;
use garnish_formats::{describe_table, discover_tables, load_table_in, save_table, table_format};
use garnish_model::{APP, PortType};
use garnish_operations::{OpOutput, specs};
use kitchen_client::{Cancel, Job, Local, Produced, Runner, RuntimeError, SourceEntry, Target};
use kitchen_contract::{Catalog, Endpoint, Type};
use kitchen_scripts::Script;

mod node;
mod script;
#[cfg(test)]
mod tests;

use script::Scripts;

/// Subfolder inside `.garnish/` holding user and agent script ops.
pub const OPS_DIR: &str = "ops";

pub use garnish_model::script_options;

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
    /// Where its script ops are (read again for each run).
    folder: PathBuf,
    /// The screens' work: tables kept open (rows by range), views drawn, figures, saves.
    service: garnish_service::Service,
    /// Tables outside the folder open (by full path).
    anywhere: bool,
}

impl GarnishRunner {
    /// The desktop app's: it opens any file its user chose.
    pub fn new(folder: &Path, target: ComputeTarget) -> Self {
        Self::over(folder, target, garnish_service::Disk::anywhere(folder), true)
    }

    /// A server's: nothing outside `folder`.
    pub fn served(folder: &Path, target: ComputeTarget) -> Self {
        Self::over(folder, target, garnish_service::Disk::new(folder), false)
    }

    fn over(folder: &Path, target: ComputeTarget, files: garnish_service::Disk, anywhere: bool) -> Self {
        Self {
            target,
            folder: folder.to_path_buf(),
            service: garnish_service::Service::new(Arc::new(files), target),
            anywhere,
        }
    }

    /// The screens' work this runner answers (`table.*`, `app.call`).
    pub fn service(&self) -> &garnish_service::Service {
        &self.service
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
    fn table_path(&self, folder: &Path, path: &str) -> Result<std::path::PathBuf, RuntimeError> {
        let p = Path::new(path);
        // An example is a name, not a file
        if path.starts_with(garnish_service::EXAMPLE) || (self.anywhere && p.is_absolute()) {
            return Ok(p.to_path_buf());
        }
        if self.anywhere {
            return kitchen_client::inside(folder, p);
        }
        kitchen_client::for_clients(folder, APP, p)
    }

    fn table_open(
        &self,
        _folder: &Path,
        path: &Path,
        steps: serde_json::Value,
    ) -> Result<kitchen_client::TableInfo, RuntimeError> {
        self.service.open(&path.to_string_lossy(), &steps).map_err(RuntimeError::NotFound)
    }

    fn table_range(
        &self,
        table: &str,
        columns: &[String],
        start: u64,
        len: u64,
        view: &serde_json::Value,
    ) -> Result<(u64, Vec<u8>), RuntimeError> {
        self.service.rows(table, columns, start, len, view).map_err(RuntimeError::Invalid)
    }

    fn table_close(&self, table: &str) -> Result<(), RuntimeError> {
        self.service.close(table);
        Ok(())
    }

    fn app_call(
        &self,
        _folder: &Path,
        method: &str,
        body: serde_json::Value,
    ) -> Result<serde_json::Value, RuntimeError> {
        self.service.call(method, &body).map_err(RuntimeError::Invalid)
    }

    fn run(&self, job: &Job, cancel: &Cancel, progress: &mut dyn FnMut(usize, usize)) -> Result<Vec<Produced>, String> {
        if cancel.is_cancelled() {
            return Err("cancelled".into());
        }
        let mut scripts = Scripts::of(&self.folder);
        let mut sources: BTreeMap<String, garnish_core::Table> = BTreeMap::new();
        for (name, path) in &job.inputs {
            sources.insert(name.clone(), load_table_in(path, &self.folder)?);
        }
        match &job.target {
            Target::Op { op: op_id, .. } => {
                progress(0, 1);
                let out = node::run(op_id, &job.params, &sources, &mut scripts, self.target)?;
                progress(1, 1);
                out.into_iter().map(|(port, o)| Self::write_output(&job.out_dir, &port, o)).collect()
            }
            Target::Pipeline { pipeline } => {
                let (cat, _) = catalog(scripts.list());
                let plan = pipeline
                    .check(&cat)
                    .map_err(|probs| probs.into_iter().map(|p| p.to_string()).collect::<Vec<_>>().join("; "))?;
                let total = plan.order.len().max(1);
                // What each node gave, by node and port
                let mut done: BTreeMap<(String, String), OpOutput> = BTreeMap::new();
                let table_at = |done: &BTreeMap<(String, String), OpOutput>, e: &Endpoint| match &e.port {
                    None => sources.get(&e.node).cloned(),
                    Some(port) => match done.get(&(e.node.clone(), port.clone())) {
                        Some(OpOutput::Table(t)) => Some(t.clone()),
                        _ => None,
                    },
                };
                for (step, node_id) in plan.order.iter().enumerate() {
                    if cancel.is_cancelled() {
                        return Err("cancelled".into());
                    }
                    let node = pipeline.nodes.get(node_id).ok_or_else(|| format!("missing node `{node_id}`"))?;
                    let mut inputs = BTreeMap::new();
                    for e in pipeline.edges.iter().filter(|e| e.1.node == *node_id) {
                        let t = table_at(&done, &e.0)
                            .ok_or_else(|| format!("node `{node_id}`: `{}` is not a table", e.0.node))?;
                        inputs.insert(e.1.port.clone().unwrap_or_else(|| "table".into()), t);
                    }
                    // A node with no connection reads the first source
                    if inputs.is_empty()
                        && let Some(t) = sources.values().next()
                    {
                        inputs.insert("table".into(), t.clone());
                    }
                    let out = node::run(&node.op, &node.params, &inputs, &mut scripts, self.target)
                        .map_err(|e| format!("node `{node_id}`: {e}"))?;
                    for (port, o) in out {
                        done.insert((node_id.clone(), port), o);
                    }
                    progress(step + 1, total);
                }

                let mut produced = Vec::new();
                for (out_name, e) in &pipeline.outputs {
                    let port = e.port.clone().unwrap_or_else(|| "result".into());
                    if let Some(o) = done.get(&(e.node.clone(), port)) {
                        produced.push(Self::write_output(&job.out_dir, out_name, o.clone())?);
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
    Local::new(APP, cat, folder, Arc::new(GarnishRunner::new(folder, target)), workers)
}

/// [`local`] for a server: its tables, saves and figures stay inside `folder`.
pub fn served(folder: &Path, target: ComputeTarget, workers: usize) -> Result<Local, RuntimeError> {
    let found = scripts(folder);
    let (cat, _) = catalog(&found);
    Local::new(APP, cat, folder, Arc::new(GarnishRunner::served(folder, target)), workers)
}
