//! The pipeline spec: what an analysis file holds (TOML or JSON). Each node reads tables (the
//! input table, or other nodes' results) and gives one.
//!
//! ```toml
//! schema_version = 1
//!
//! [[nodes]]
//! id = "summary"
//! op = "describe"
//! inputs = ["input"]
//! params = { value = "rate", by = ["condition"] }
//!
//! [[nodes]]
//! id = "post_hoc"
//! op = "pairwise"
//! inputs = ["input"]
//! params = { value = "rate", by = ["condition"], test = "welch", correction = "holm" }
//! ```
//!
//! Change the format only together with [`SCHEMA_VERSION`] and a migration step (the session
//! document's `migrate.rs` holds the pattern); `docs/public/schemas/pipeline.schema.json` is
//! generated from these types and checked by a test.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{PipelineError, PipelineResult};

/// The version of the spec format this code writes and reads.
pub const SCHEMA_VERSION: u32 = 1;

/// The name of the data a pipeline starts from, as a node's input.
pub const INPUT: &str = "input";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PipelineSpec {
    pub schema_version: u32,
    #[serde(default)]
    pub nodes: Vec<Node>,
}

/// One operation of the graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Node {
    /// Unique in the pipeline; other nodes read this node's output by it.
    pub id: String,
    /// The operation's name in the run registry (`run::Registry`).
    pub op: String,
    /// Node ids or [`INPUT`].
    pub inputs: Vec<String>,
    /// The operation's parameters; missing ones take the operation's visible defaults.
    #[serde(default)]
    pub params: BTreeMap<String, serde_json::Value>,
}

impl Default for PipelineSpec {
    fn default() -> Self {
        Self { schema_version: SCHEMA_VERSION, nodes: Vec::new() }
    }
}

impl PipelineSpec {
    /// The nodes in an order where every node comes after its inputs, or why there is none.
    pub fn order(&self) -> PipelineResult<Vec<&Node>> {
        if self.schema_version > SCHEMA_VERSION {
            return Err(PipelineError::TooNew { found: self.schema_version, supported: SCHEMA_VERSION });
        }
        let mut ids = BTreeSet::new();
        for node in &self.nodes {
            if !ids.insert(node.id.as_str()) || node.id == INPUT {
                return Err(PipelineError::DuplicateNode(node.id.clone()));
            }
        }
        for node in &self.nodes {
            if let Some(input) = node.inputs.iter().find(|i| *i != INPUT && !ids.contains(i.as_str())) {
                return Err(PipelineError::UnknownInput { node: node.id.clone(), input: input.clone() });
            }
        }
        // Kahn's algorithm, keeping the file's order among ready nodes
        let mut done: BTreeSet<&str> = BTreeSet::from([INPUT]);
        let mut order = Vec::with_capacity(self.nodes.len());
        while order.len() < self.nodes.len() {
            let ready = self
                .nodes
                .iter()
                .find(|n| !done.contains(n.id.as_str()) && n.inputs.iter().all(|i| done.contains(i.as_str())));
            match ready {
                Some(node) => {
                    done.insert(&node.id);
                    order.push(node);
                }
                None => {
                    let stuck = self.nodes.iter().find(|n| !done.contains(n.id.as_str())).expect("a node is left");
                    return Err(PipelineError::Cycle(stuck.id.clone()));
                }
            }
        }
        Ok(order)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn node(id: &str, inputs: &[&str]) -> Node {
        Node {
            id: id.into(),
            op: "describe".into(),
            inputs: inputs.iter().map(|s| s.to_string()).collect(),
            params: Default::default(),
        }
    }

    #[test]
    fn orders_nodes_after_their_inputs() {
        let spec = PipelineSpec { nodes: vec![node("b", &["a"]), node("a", &[INPUT])], ..Default::default() };
        let ids: Vec<&str> = spec.order().unwrap().iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["a", "b"]);
    }

    #[test]
    fn refuses_cycles_unknown_inputs_and_newer_versions() {
        let cycle = PipelineSpec { nodes: vec![node("a", &["b"]), node("b", &["a"])], ..Default::default() };
        assert!(matches!(cycle.order(), Err(PipelineError::Cycle(_))));
        let unknown = PipelineSpec { nodes: vec![node("a", &["nope"])], ..Default::default() };
        assert!(matches!(unknown.order(), Err(PipelineError::UnknownInput { .. })));
        let newer = PipelineSpec { schema_version: SCHEMA_VERSION + 1, ..Default::default() };
        assert!(matches!(newer.order(), Err(PipelineError::TooNew { .. })));
    }

    /// The committed JSON Schema is the one these types generate: a format change shows in review.
    #[test]
    fn committed_schema_is_current() {
        let schema = serde_json::to_string_pretty(&schemars::schema_for!(PipelineSpec)).unwrap() + "\n";
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/public/schemas/pipeline.schema.json");
        if std::env::var_os("UPDATE_SCHEMAS").is_some() {
            std::fs::write(path, &schema).unwrap();
        }
        let committed = std::fs::read_to_string(path).unwrap_or_default();
        assert!(committed == schema, "{path} is stale: run the tests with UPDATE_SCHEMAS=1 and commit it");
    }
}
