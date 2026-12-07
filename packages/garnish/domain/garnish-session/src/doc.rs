//! The session document as a whole.

use std::path::Path;

use garnish_core::CurationStep;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{AnalysisDoc, FigureDoc, ViewDoc};

/// The version of the session format this code writes and reads ([`crate::migrate`] reads the
/// older ones).
pub const SESSION_VERSION: u32 = 3;

/// Complete serializable session document (`session.json`), which compiles live to `pipeline.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SessionDoc {
    /// Its format's version.
    #[serde(default = "first_version")]
    pub schema_version: u32,
    /// The table it reads: a path (a relative one is beside the session), or an example's title.
    pub source: Option<String>,
    /// That file as it was when the session was saved: a reader warns when it is not the same now.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    /// (kitchen-table's `SourceState` as JSON: size and date, or a folder's; any target reads it.)
    pub source_state: Option<serde_json::Value>,
    /// Explore's steps on the table, before everything else.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub curation: Vec<CurationStep>,
    /// The palette's name (a built-in one, or one in `.garnish/palettes/`).
    pub palette: String,
    /// Plots: Explore's free plots, and each analysis's (`analysis` set).
    pub views: Vec<ViewDoc>,
    /// The Statistics analyses.
    #[serde(default)]
    pub analyses: Vec<AnalysisDoc>,
    /// The saved figures.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub figures: Vec<FigureDoc>,
}

/// Sessions written before the version was kept.
fn first_version() -> u32 {
    1
}

impl Default for SessionDoc {
    fn default() -> Self {
        Self {
            schema_version: SESSION_VERSION,
            source: None,
            source_state: None,
            curation: Vec::new(),
            palette: "Okabe-Ito".into(),
            views: Vec::new(),
            analyses: Vec::new(),
            figures: Vec::new(),
        }
    }
}

impl SessionDoc {
    /// A session from its JSON, of this version or an older one.
    pub fn from_json(text: &str) -> Result<Self, String> {
        let value: serde_json::Value =
            serde_json::from_str(text).map_err(|e| format!("session.json is not JSON: {e}"))?;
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

    /// Why the table at `path` is not the one the session was saved with, when it is not.
    #[cfg(not(target_family = "wasm"))]
    pub fn source_changed(&self, path: &Path) -> Option<String> {
        use garnish_core::kitchen_dataframe::mapped::SourceState;
        let saved = self.source_state.as_ref()?;
        let now = SourceState::of(path).and_then(|s| serde_json::to_value(s).ok());
        (now.as_ref() != Some(saved))
            .then(|| format!("{} changed since the session was saved: its results may differ", path.display()))
    }

    /// `table` after the session's curation, or the first step that fails.
    pub fn curated(&self, table: &garnish_core::Table) -> Result<garnish_core::Table, String> {
        garnish_core::apply_curation(table, &self.curation).into_table(&self.curation)
    }

    /// Its analysis `id`.
    pub fn analysis(&self, id: usize) -> Option<&AnalysisDoc> {
        self.analyses.iter().find(|a| a.id == id)
    }
}
