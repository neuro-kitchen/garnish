//! kitchen.toml: the project's description, as xtask reads it.

use std::path::Path;

use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Kitchen {
    pub project: Project,
    pub build: Build,
    #[serde(default)]
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub rules: Rules,
}

#[derive(Debug, Deserialize)]
pub struct Project {
    pub prefix: String,
    pub license: String,
    /// Computes on the GPU: `new-op` writes a kernel, else a host operation.
    #[serde(default = "yes")]
    pub gpu: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Deserialize)]
pub struct Build {
    #[serde(default)]
    pub exclude: Vec<String>,
    pub profile: String,
}

#[derive(Debug, Deserialize)]
pub struct Layer {
    pub name: String,
    pub crates: Vec<String>,
    /// External dependency name prefixes forbidden in this layer (e.g. `kitchen-`, `gpui`).
    #[serde(default)]
    pub forbid: Vec<String>,
    /// Exact dependency names exempted from `forbid` (e.g. `kitchen-compute`).
    #[serde(default)]
    pub allow: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct Rules {
    #[serde(default)]
    pub forbidden: Vec<Forbidden>,
    #[serde(default)]
    pub isolated: Vec<Isolated>,
}

/// A dependency no crate may name, and what to use instead.
#[derive(Debug, Deserialize)]
pub struct Forbidden {
    #[serde(rename = "crate")]
    pub name: String,
    #[serde(rename = "use")]
    pub instead: String,
    /// Crates that may still name it (a migration in progress).
    #[serde(default)]
    pub allowed_in: Vec<String>,
}

/// A crate under another licence, and the only crates that may depend on it.
#[derive(Debug, Deserialize)]
pub struct Isolated {
    #[serde(rename = "crate")]
    pub name: String,
    pub license: String,
    pub dependents: Vec<String>,
}

impl Kitchen {
    pub fn load(root: &Path) -> Result<Self, String> {
        let path = root.join("kitchen.toml");
        let text = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The layer index of `crate_name` (0 is the lowest), if it is in one.
    pub fn layer_of(&self, crate_name: &str) -> Option<usize> {
        self.layers.iter().position(|layer| layer.crates.iter().any(|c| c == crate_name))
    }

    pub fn isolated(&self, crate_name: &str) -> Option<&Isolated> {
        self.rules.isolated.iter().find(|i| i.name == crate_name)
    }
}
