//! Running a spec: each node's operation, looked up by name in a [`Registry`], over host values.
//! Element-wise chains for now: one input per node, every output the input's length. Operations
//! with other shapes register their own output sizes when they come.

use std::collections::BTreeMap;

use garnish_ops::scale::{Scale, scale};

use crate::spec::INPUT;
use crate::{Node, PipelineError, PipelineResult, PipelineSpec};

/// An operation as the pipeline runs it: the input values and the node's parameters, giving the
/// output values.
pub type OpFn = fn(&[f32], &Node) -> PipelineResult<Vec<f32>>;

/// Operations by name. The domain and plugins add theirs with [`Registry::register`].
pub struct Registry {
    ops: BTreeMap<&'static str, OpFn>,
}

impl Registry {
    /// The operations of garnish-ops.
    pub fn builtin() -> Self {
        let mut registry = Self { ops: BTreeMap::new() };
        registry.register("scale", run_scale);
        registry
    }

    pub fn register(&mut self, name: &'static str, op: OpFn) {
        self.ops.insert(name, op);
    }

    /// The operations' names, sorted.
    pub fn names(&self) -> Vec<&'static str> {
        self.ops.keys().copied().collect()
    }

    fn get(&self, node: &Node) -> PipelineResult<OpFn> {
        self.ops.get(node.op.as_str()).copied().ok_or_else(|| PipelineError::UnknownOp {
            node: node.id.clone(),
            op: node.op.clone(),
            known: self.ops.keys().copied().collect::<Vec<_>>().join(", "),
        })
    }
}

/// Runs `spec` on `input` and returns every node's output by id.
pub fn run(registry: &Registry, spec: &PipelineSpec, input: Vec<f32>) -> PipelineResult<BTreeMap<String, Vec<f32>>> {
    let order = spec.order()?;
    let mut outputs: BTreeMap<String, Vec<f32>> = BTreeMap::from([(INPUT.to_string(), input)]);
    for node in order {
        let op = registry.get(node)?;
        let output = op(&outputs[node.inputs.first().map_or(INPUT, String::as_str)], node)?;
        outputs.insert(node.id.clone(), output);
    }
    outputs.remove(INPUT);
    Ok(outputs)
}

/// A number parameter of `node`, or `default` when the spec leaves it out.
pub fn param_f64(node: &Node, name: &str, default: f64) -> PipelineResult<f64> {
    match node.params.get(name) {
        None => Ok(default),
        Some(value) => value.as_f64().ok_or_else(|| PipelineError::Parameter {
            node: node.id.clone(),
            param: name.to_string(),
            message: format!("expected a number, got {value}"),
        }),
    }
}
fn run_scale(input: &[f32], node: &Node) -> PipelineResult<Vec<f32>> {
    let defaults = Scale::default();
    let params = Scale {
        factor: param_f64(node, "factor", defaults.factor)?,
        offset: param_f64(node, "offset", defaults.offset)?,
    };
    Ok(scale(input, params))
}
