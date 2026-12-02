//! Which pairs differ, after an omnibus test.

use kitchen_contract::ParamSpec;

use super::params::*;
use super::{OpDef, def};
use crate::Kind::*;

pub(super) fn defs() -> Vec<OpDef> {
    let t = garnish_model::PortType::Table;
    vec![
        def(
            "garnish:pairwise",
            "Pairwise tests",
            PostHoc,
            "Every pair of groups, p-values adjusted",
            t,
            vec![value(), by("group"), ParamSpec::switch("rank", false), correction()],
            include_str!("../../docs/pairwise.md"),
        ),
        def(
            "garnish:tukey_hsd",
            "Tukey HSD",
            PostHoc,
            "Pairs of means after an ANOVA",
            t,
            vec![value(), by("group")],
            include_str!("../../docs/tukey_hsd.md"),
        ),
        def(
            "garnish:dunn",
            "Dunn",
            PostHoc,
            "Pairs by ranks after Kruskal–Wallis",
            t,
            vec![value(), by("group"), correction()],
            include_str!("../../docs/dunn.md"),
        ),
    ]
}
