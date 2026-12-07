//! Every built-in op: its contract (`OpSpec`), its kind and its explainer, one file per family.

mod compare;
mod describe;
mod figures;
mod models;
mod multivariate;
mod params;
mod post_hoc;
mod tables;

use garnish_model::PortType;
use kitchen_contract::{OpSpec, ParamSpec, PortSpec};

use crate::Kind;

/// One op: its contract, its kind, its explainer.
pub struct OpDef {
    pub spec: OpSpec,
    pub kind: Kind,
    pub doc: &'static str,
}

fn def(
    id: &str,
    title: &str,
    kind: Kind,
    summary: &str,
    out: PortType,
    params: Vec<ParamSpec>,
    doc: &'static str,
) -> OpDef {
    let mut s = OpSpec::new(id, title).family(kind.group()).summary(summary);
    s.inputs = vec![PortSpec::new("table", PortType::Table.name())];
    s.outputs = vec![PortSpec::new("result", out.name())];
    s.params = params;
    OpDef { spec: s, kind, doc }
}

/// Every built-in op, family by family.
pub fn defs() -> Vec<OpDef> {
    [
        describe::defs(),
        compare::defs(),
        post_hoc::defs(),
        models::defs(),
        multivariate::defs(),
        figures::defs(),
        tables::defs(),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// Every built-in op as `kitchen-contract` specs.
pub fn specs() -> Vec<OpSpec> {
    defs().into_iter().map(|d| d.spec).collect()
}

/// The kind of op `id`.
pub fn kind(id: &str) -> Option<Kind> {
    defs().into_iter().find(|d| d.spec.id == id).map(|d| d.kind)
}

/// The explainer of op `id` (Markdown).
pub fn doc(id: &str) -> Option<&'static str> {
    defs().into_iter().find(|d| d.spec.id == id).map(|d| d.doc)
}
