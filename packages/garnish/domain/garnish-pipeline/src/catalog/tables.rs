//! Tables.

use kitchen_contract::ParamSpec;

use super::{OpDef, def};
use crate::Kind::*;

pub(super) fn defs() -> Vec<OpDef> {
    vec![def(
        "garnish:curate",
        "Curate",
        Curate,
        "Filter, sort, fill and derive, as Explore's steps",
        garnish_data::PortType::Table,
        vec![ParamSpec::text("steps", "")],
        include_str!("../../docs/curate.md"),
    )]
}
