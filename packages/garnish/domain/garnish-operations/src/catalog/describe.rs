//! Describing values and checking normality.

use super::params::*;
use super::{OpDef, def};
use crate::Kind::*;

pub(super) fn defs() -> Vec<OpDef> {
    let t = garnish_model::PortType::Table;
    vec![
        def(
            "garnish:describe",
            "Describe",
            Describe,
            "Count, mean, SD, SEM, CI, median and quartiles, overall or per group",
            t,
            vec![value(), by(""), confidence()],
            include_str!("../../docs/describe.md"),
        ),
        def(
            "garnish:shapiro_wilk",
            "Shapiro–Wilk",
            Normality,
            "Whether the values (per group) could be normal",
            t,
            vec![value(), by("")],
            include_str!("../../docs/shapiro_wilk.md"),
        ),
        def(
            "garnish:ks_normal",
            "Kolmogorov–Smirnov (normal)",
            Normality,
            "Whether the values follow a normal distribution",
            t,
            vec![value()],
            include_str!("../../docs/ks_normal.md"),
        ),
    ]
}
