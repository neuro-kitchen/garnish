//! Script ops (`@garnish.op`, or `kitchen:` header lines) over tables, out of process: Python in one
//! worker for the whole run, a Rust file compiled once per version. A table's columns are Arrow files
//! the script maps, in a folder in memory (a large table's: on disk); it writes its result there. A
//! column kept by the script keeps its role, unit and label.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use garnish_core::Table;
use garnish_data::PortType;
use garnish_pipeline::OpOutput;
use kitchen_contract::{Language, ParamValue};
use kitchen_scripts::worker::scratch_root;
use kitchen_scripts::{ColumnFile, PythonWorker, RustBuild, Script, Tools};
use serde_json::{Value, json};

use crate::node::Outputs;
use crate::{script_options, scripts};

/// The folder's script ops, and the worker that runs the Python ones.
pub(crate) struct Scripts {
    folder: PathBuf,
    found: Vec<Script>,
    python: Option<PythonWorker>,
    calls: usize,
}

impl Scripts {
    /// The script ops in `folder`, as they are now.
    pub(crate) fn of(folder: &Path) -> Self {
        Self { folder: folder.to_path_buf(), found: scripts(folder), python: None, calls: 0 }
    }

    /// The scripts.
    pub(crate) fn list(&self) -> &[Script] {
        &self.found
    }

    /// Runs script op `id`; its outputs by port name.
    pub(crate) fn run(
        &mut self,
        id: &str,
        params: &BTreeMap<String, ParamValue>,
        inputs: &BTreeMap<String, Table>,
    ) -> Result<Outputs, String> {
        let script = self
            .found
            .iter()
            .find(|s| s.id() == id)
            .cloned()
            .ok_or_else(|| format!("{id}: no such script in .garnish/ops"))?;
        if !script.problems.is_empty() {
            return Err(format!("{id}: {}", script.problems.join("; ")));
        }
        let interface = script.interface.as_ref().ok_or_else(|| format!("{id}: declares no operation"))?;
        // Unique across runs of this process
        static RUN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let n = RUN.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.calls += 1;
        // Memory is for small tables
        let bytes: usize = inputs.values().map(|t| t.height() * t.width() * 8).sum();
        let root = if bytes > 256_000_000 {
            kitchen_services::project::ProjectLayout::new(&self.folder, "garnish").cache_dir()
        } else {
            scratch_root()
        };
        let dir = CallDir(root.join(format!("garnish-{}-{n}-{}", std::process::id(), self.calls)));
        std::fs::create_dir_all(&dir.0).map_err(|e| format!("{}: {e}", dir.0.display()))?;

        let mut files = serde_json::Map::new();
        let mut meta = String::new();
        for port in &interface.inputs {
            let Some(t) = inputs.get(&port.name) else {
                if port.optional {
                    continue;
                }
                return Err(format!("{id}: input `{}` is not connected", port.name));
            };
            meta.push_str(&format!("table\t{}\n", port.name));
            let mut columns = Vec::new();
            for (i, c) in t.names().iter().enumerate() {
                let f = t
                    .column_file(c, &dir.0.join(format!("{}.{i}.arrow", port.name)))
                    .map_err(|e| format!("{id}: {c}: {e}"))?;
                let f = ColumnFile { file: f.file, values: f.values, offsets: f.offsets };
                meta.push_str(&f.line(&port.name, c));
                columns.push(f.json(c));
            }
            let file = format!("{}.json", port.name);
            let manifest = json!({ "rows": t.height(), "columns": columns });
            std::fs::write(dir.0.join(&file), manifest.to_string()).map_err(|e| e.to_string())?;
            files.insert(port.name.clone(), json!({"file": file, "format": "columns"}));
        }
        // Defaults filled: a pipeline keeps only what was changed
        let mut values: BTreeMap<String, Value> =
            interface.params.iter().map(|p| (p.name.clone(), p.default.to_json())).collect();
        for (k, v) in params {
            if values.contains_key(k) {
                values.insert(k.clone(), v.to_json());
            }
        }
        let outputs: Vec<&str> = interface.outputs.iter().map(|p| p.name.as_str()).collect();
        for port in &interface.outputs {
            if port.ty.as_str() != PortType::Table.name() && port.ty.as_str() != PortType::Stats.name() {
                return Err(format!("{id}: output `{}` is a {}: a script gives tables", port.name, port.ty.as_str()));
            }
        }

        let written: BTreeMap<String, String> = match script.language {
            Language::Python => {
                let request = json!({
                    "function": interface.function, "inputs": files, "params": values,
                    "piece": null, "outputs": outputs, "tables": "arrow",
                });
                std::fs::write(dir.0.join("request.json"), request.to_string()).map_err(|e| e.to_string())?;
                let folder = &self.folder;
                let worker = self
                    .python
                    .get_or_insert_with(|| PythonWorker::new(&Tools::for_project(folder), &script_options()));
                worker.call(&script.path, &dir.0)?.into_iter().map(|(k, f)| (k, f.file)).collect()
            }
            Language::Rust => {
                let [output] = outputs.as_slice() else { return Err(format!("{id}: a Rust script gives one table")) };
                for (name, v) in &values {
                    match v.as_f64().or(v.as_bool().map(f64::from)) {
                        Some(x) => meta.push_str(&format!("param {name} {x}\n")),
                        None => meta.push_str(&format!(
                            "text {name} {}\n",
                            v.as_str().map(String::from).unwrap_or_else(|| v.to_string())
                        )),
                    }
                }
                let file = format!("{output}.out.csv");
                meta.push_str(&format!("output {output} {file}\n"));
                std::fs::write(dir.0.join("meta.txt"), meta).map_err(|e| e.to_string())?;
                let exe = RustBuild::new(&Tools::for_project(&self.folder)).build(&script.path)?;
                let out = Command::new(&exe).arg(&dir.0).output().map_err(|e| format!("{}: {e}", exe.display()))?;
                if !out.status.success() {
                    return Err(format!("{id}: {}", String::from_utf8_lossy(&out.stderr).trim()));
                }
                BTreeMap::from([(output.to_string(), file)])
            }
        };

        let mut result = Vec::new();
        for name in outputs {
            let file = written.get(name).ok_or_else(|| format!("{id}: gave no `{name}`"))?;
            if !file.ends_with(".csv") && !file.ends_with(".arrow") {
                return Err(format!("{id}: `{name}` is not a table (return a data frame or a list of rows)"));
            }
            let mut t = garnish_formats::load_table(&dir.0.join(file))?;
            for c in t.names() {
                if let Some(from) = inputs.values().find(|i| i.has(&c)) {
                    let _ = t.set_meta(&c, from.meta(&c));
                }
            }
            result.push((name.to_string(), OpOutput::Table(t)));
        }
        Ok(result)
    }
}

/// A call's folder, removed when the call ends.
struct CallDir(PathBuf);

impl Drop for CallDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
