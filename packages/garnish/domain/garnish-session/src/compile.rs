//! The session (its curation, analyses, step columns and figures) as a pipeline (`pipeline.json`): the same ops, run headless or chained in
//! `kitchen-orchestrate`.

use garnish_model::PortType;
use kitchen_contract::{Endpoint, Node, ParamValue, Pipeline};

use crate::SessionDoc;

impl SessionDoc {
    /// The session as a `kitchen_contract::Pipeline` that can run headless or be chained in
    /// `kitchen-orchestrate`: the table as its source, each analysis a node writing its result,
    /// each plot's column steps (PCA, clustering) nodes writing the columns they add.
    pub fn compile_pipeline(&self) -> Pipeline {
        let mut g = Pipeline::new(garnish_model::APP);
        g.sources.insert("table".into(), PortType::Table.contract());
        // Everything reads the curated table
        let mut table = Endpoint::source("table");
        if self.curation.iter().any(|s| s.enabled) {
            let steps = serde_json::to_string(&self.curation).unwrap_or_default();
            g.nodes.insert("curate".into(), Node::new("garnish:curate").with("steps", ParamValue::Text(steps)));
            g.connect(table, Endpoint::port("curate", "table"));
            table = Endpoint::port("curate", "result");
        }
        let defs = garnish_operations::defs();
        let takes = |op: &str, k: &str| {
            defs.iter().find(|d| d.spec.id == op).is_some_and(|d| d.spec.params.iter().any(|p| p.name == k))
        };
        for a in &self.analyses {
            let id = format!("a{}", a.id);
            let mut node = Node::new(a.op.clone());
            for (k, v) in a.params() {
                if takes(&a.op, &k) {
                    node = node.with(k, v);
                }
            }
            g.nodes.insert(id.clone(), node);
            g.connect(table.clone(), Endpoint::port(id.clone(), "table"));
            g.outputs.insert(id.clone(), Endpoint::port(id, "result"));
        }
        for view in &self.views {
            let mut upstream = table.clone();
            let mut feed = view.columns.clone();
            for (ti, op) in view.transforms.iter().enumerate() {
                let nid = format!("v{}_step{}", view.id, ti + 1);
                let mut node = Node::new(op.clone());
                for (k, v) in view.step_params.get(op).cloned().unwrap_or_default() {
                    node = node.with(k, v);
                }
                if !feed.is_empty() && takes(op, "columns") {
                    node.params.entry("columns".into()).or_insert(ParamValue::Text(feed.join(", ")));
                }
                g.nodes.insert(nid.clone(), node);
                g.connect(upstream, Endpoint::port(nid.clone(), "table"));
                upstream = Endpoint::port(nid.clone(), "result");
                // The next step reads what this one wrote (its scores)
                feed = Vec::new();
                g.outputs.insert(nid.clone(), Endpoint::port(nid, "result"));
            }
        }
        for figure in &self.figures {
            let id = format!("f{}", figure.id);
            let mut node =
                Node::new("garnish:plot").with("spec", ParamValue::Text(figure.drawing.to_json().unwrap_or_default()));
            if let Some(view) = figure.view.as_ref().filter(|v| !v.transforms.is_empty()) {
                let steps = serde_json::to_string(&view.column_steps()).unwrap_or_default();
                node = node.with("steps", ParamValue::Text(steps));
            }
            g.nodes.insert(id.clone(), node);
            g.connect(table.clone(), Endpoint::port(id.clone(), "table"));
            g.outputs.insert(id.clone(), Endpoint::port(id, "result"));
        }
        g
    }
}
