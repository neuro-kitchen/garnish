//! The session document as a whole.

use std::path::Path;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{AnalysisDoc, ViewDoc};

/// The version of the session format this code writes and reads ([`crate::migrate`] reads the
/// older ones).
pub const SESSION_VERSION: u32 = 2;

/// Complete serializable session document (`session.json`), which compiles live to `pipeline.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SessionDoc {
    /// Its format's version.
    #[serde(default = "first_version")]
    pub schema_version: u32,
    /// The table it reads.
    pub source: Option<String>,
    /// The palette's name (a built-in one, or one in `.garnish/palettes/`).
    pub palette: String,
    /// Plots: Explore's free plots, and each analysis's (`analysis` set).
    pub views: Vec<ViewDoc>,
    /// The Statistics analyses.
    #[serde(default)]
    pub analyses: Vec<AnalysisDoc>,
}

/// Sessions written before the version was kept.
fn first_version() -> u32 {
    1
}

impl Default for SessionDoc {
    fn default() -> Self {
        Self { schema_version: SESSION_VERSION, source: None, palette: "Okabe-Ito".into(), views: Vec::new(), analyses: Vec::new() }
    }
}

impl SessionDoc {
    /// A session from its JSON, of this version or an older one.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let value: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("session.json is not JSON: {e}"))?;
        crate::migrate::migrate(value)
    }

    /// The session as JSON, at this version.
    pub fn to_json(&self) -> String {
        let mut doc = self.clone();
        doc.schema_version = SESSION_VERSION;
        serde_json::to_string_pretty(&doc).unwrap_or_default()
    }

    /// Reads `path`.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_json(&text)
    }

    /// Writes `path`.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        std::fs::write(path, self.to_json()).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// Its view `id`.
    pub fn view(&self, id: usize) -> Option<&ViewDoc> {
        self.views.iter().find(|v| v.id == id)
    }

    /// Its analysis `id`.
    pub fn analysis(&self, id: usize) -> Option<&AnalysisDoc> {
        self.analyses.iter().find(|a| a.id == id)
    }
}
