//! `cargo xtask check-layers`: the architecture's rules (kitchen.toml), checked against what the
//! manifests actually declare (`cargo metadata`).
//!
//! 1. Every workspace crate is in exactly one layer, or isolated (a new crate must be placed).
//! 2. A crate's normal and build dependencies are in its own layer or below. Dev-dependencies may
//!    reach higher (a test may drive the pipeline), but never an isolated crate.
//! 3. No crate names a forbidden dependency (Polars outside kitchen-table, …).
//! 4. An isolated crate (another licence) is a dependency only of the crates listed for it, and
//!    declares the licence listed; every other crate has the project's licence.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use serde::Deserialize;

use crate::TaskResult;
use crate::config::Kitchen;

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    license: Option<String>,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    /// The package's own name (a `rename` does not change it).
    name: String,
    /// `None` for normal dependencies, `"dev"` or `"build"`.
    kind: Option<String>,
}

pub fn check(root: &Path) -> TaskResult {
    let config = Kitchen::load(root)?;
    let metadata = metadata(root)?;
    let workspace: BTreeMap<&str, &Package> = metadata.packages.iter().map(|p| (p.name.as_str(), p)).collect();
    let mut problems = Vec::new();

    for layer in &config.layers {
        for name in &layer.crates {
            if !workspace.contains_key(name.as_str()) {
                problems.push(format!(
                    "kitchen.toml: layer `{}` names `{name}`, which is not a workspace crate",
                    layer.name
                ));
            }
        }
    }

    for package in workspace.values() {
        let own_layer = config.layer_of(&package.name);
        let isolated = config.isolated(&package.name);

        // 1. Placed
        if own_layer.is_none() && isolated.is_none() {
            problems.push(format!(
                "`{}` is in no layer of kitchen.toml (place it, or list it under [rules.isolated])",
                package.name
            ));
        }

        // 4. Licence
        let declared = package.license.as_deref().unwrap_or("(none)");
        let expected = isolated.map_or(config.project.license.as_str(), |i| i.license.as_str());
        if declared != expected {
            problems
                .push(format!("`{}` declares licence `{declared}`, kitchen.toml expects `{expected}`", package.name));
        }

        for dependency in &package.dependencies {
            let dev = dependency.kind.as_deref() == Some("dev");

            // 3. Forbidden
            if let Some(rule) = config.rules.forbidden.iter().find(|f| f.name == dependency.name) {
                if !rule.allowed_in.contains(&package.name) {
                    problems.push(format!(
                        "`{}` depends on `{}`: use `{}` instead",
                        package.name, dependency.name, rule.instead
                    ));
                }
            }

            // 3b. Per-layer forbidden prefixes (decision 0018)
            if !dev {
                if let Some(own) = own_layer {
                    let layer = &config.layers[own];
                    let allowed = layer.allow.iter().any(|a| a == &dependency.name);
                    if !allowed && layer.forbid.iter().any(|prefix| dependency.name.starts_with(prefix)) {
                        problems.push(format!(
                            "`{}` (layer `{}`) depends on `{}`, which is forbidden in this layer",
                            package.name, layer.name, dependency.name
                        ));
                    }
                }
            }

            // 4. Isolated
            if let Some(rule) = config.isolated(&dependency.name) {
                if !rule.dependents.contains(&package.name) {
                    problems.push(format!(
                        "`{}` depends on `{}` ({}): only {:?} may (run it as a separate program, never link it)",
                        package.name, dependency.name, rule.license, rule.dependents
                    ));
                }
                continue;
            }

            // 2. Layers (workspace crates only)
            if dev || !workspace.contains_key(dependency.name.as_str()) {
                continue;
            }
            if let (Some(own), Some(theirs)) = (own_layer, config.layer_of(&dependency.name)) {
                if theirs > own {
                    problems.push(format!(
                        "`{}` (layer `{}`) depends on `{}` (layer `{}`), a higher layer",
                        package.name, config.layers[own].name, dependency.name, config.layers[theirs].name
                    ));
                }
            }
        }
    }

    if problems.is_empty() {
        eprintln!("xtask: {} crates, every one in its layer", workspace.len());
        Ok(())
    } else {
        for problem in &problems {
            eprintln!("  {problem}");
        }
        Err(format!("{} architecture rule(s) broken (kitchen.toml, ARCHITECTURE.md)", problems.len()))
    }
}

/// The workspace's own packages with their declared dependencies (`--no-deps`: nothing resolved,
/// nothing downloaded).
fn metadata(root: &Path) -> Result<Metadata, String> {
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let output = Command::new(cargo)
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !output.status.success() {
        return Err(format!("cargo metadata failed: {}", String::from_utf8_lossy(&output.stderr)));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("cargo metadata: {e}"))
}
