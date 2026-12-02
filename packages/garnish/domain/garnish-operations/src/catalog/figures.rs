//! Figures.

use kitchen_contract::ParamSpec;

use super::{OpDef, def};
use crate::Kind::*;

pub(super) fn defs() -> Vec<OpDef> {
    vec![
        def(
            "garnish:plot",
            "Figure",
            Figure,
            "Render a figure or chart spec to SVG",
            garnish_model::PortType::Figure,
            vec![ParamSpec::text("spec", ""), ParamSpec::text("steps", ""), ParamSpec::text("view", "")],
            include_str!("../../docs/plot.md"),
        ),
    ]
}
