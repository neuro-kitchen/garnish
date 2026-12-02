//! Relationships, fitted curves and survival.

use kitchen_contract::ParamSpec;

use super::params::*;
use super::{OpDef, def};
use crate::Kind::*;

pub(super) fn defs() -> Vec<OpDef> {
    let t = garnish_model::PortType::Table;
    vec![
        def(
            "garnish:correlation",
            "Correlation",
            Relationship,
            "Pearson or Spearman between two columns",
            t,
            vec![
                ParamSpec::text("x", "x"),
                ParamSpec::text("y", "y"),
                ParamSpec::choice("method", &["pearson", "spearman"]),
            ],
            include_str!("../../docs/correlation.md"),
        ),
        def(
            "garnish:linear_regression",
            "Linear regression",
            Model,
            "Slope, intercept, R² and the slope's test",
            t,
            vec![ParamSpec::text("x", "x"), ParamSpec::text("y", "y")],
            include_str!("../../docs/linear_regression.md"),
        ),
        def(
            "garnish:poly_fit",
            "Polynomial fit",
            Model,
            "A polynomial of a chosen degree",
            t,
            vec![
                ParamSpec::text("x", "x"),
                ParamSpec::text("y", "y"),
                ParamSpec::integer("degree", 2).range(1.0, 10.0),
            ],
            include_str!("../../docs/poly_fit.md"),
        ),
        def(
            "garnish:curve_fit",
            "Curve fit",
            Model,
            "Exponential, 4PL, Gaussian or Michaelis–Menten",
            t,
            vec![
                ParamSpec::text("x", "x"),
                ParamSpec::text("y", "y"),
                ParamSpec::choice("model", &["sigmoid_4pl", "exponential", "gaussian", "michaelis_menten"]),
            ],
            include_str!("../../docs/curve_fit.md"),
        ),
        def(
            "garnish:kaplan_meier",
            "Kaplan–Meier",
            Survival,
            "Survival over time, per group",
            t,
            vec![ParamSpec::text("time", "time"), ParamSpec::text("event", "event"), by(""), confidence()],
            include_str!("../../docs/kaplan_meier.md"),
        ),
        def(
            "garnish:log_rank",
            "Log-rank test",
            Survival,
            "Whether two survival curves differ",
            t,
            vec![ParamSpec::text("time", "time"), ParamSpec::text("event", "event"), by("group")],
            include_str!("../../docs/log_rank.md"),
        ),
    ]
}
