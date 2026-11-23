use std::collections::BTreeMap;

use garnish_pipeline::PipelineSpec;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The version of the session format this code writes. Bump it with every change to these types
/// that an older file does not already satisfy, and add the step to `migrate.rs`.
pub const SCHEMA_VERSION: u32 = 1;

/// A session: the data it opened, the processing, the views, and what plugins keep.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Document {
    pub schema_version: u32,
    pub name: String,
    /// Files the session reads, as the user picked them (paths or URLs).
    #[serde(default)]
    pub sources: Vec<String>,
    /// The processing applied to the sources.
    #[serde(default)]
    pub pipeline: PipelineSpec,
    #[serde(default)]
    pub views: Vec<ViewDoc>,
}

/// One view of the data (a tab, a figure).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ViewDoc {
    /// Unique in the session.
    pub id: String,
    /// The pipeline node shown (`"input"`: the unprocessed data).
    pub node: String,
    /// What each app plugin keeps for this view, under the plugin's id: any JSON, versioned by the
    /// plugin itself. The core app never reads it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub plugins: BTreeMap<String, serde_json::Value>,
}

impl Document {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            schema_version: SCHEMA_VERSION,
            name: name.into(),
            sources: Vec::new(),
            pipeline: PipelineSpec::default(),
            views: Vec::new(),
        }
    }

    pub fn view(&self, id: &str) -> Option<&ViewDoc> {
        self.views.iter().find(|v| v.id == id)
    }
}
