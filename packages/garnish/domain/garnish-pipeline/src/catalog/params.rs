//! Parameters several ops share.

use kitchen_contract::ParamSpec;

pub(super) fn value() -> ParamSpec {
    ParamSpec::text("value", "value")
}
pub(super) fn by(default: &str) -> ParamSpec {
    ParamSpec::text("by", default)
}
pub(super) fn alternative() -> ParamSpec {
    ParamSpec::choice("alternative", &["two-sided", "less", "greater"])
}
pub(super) fn confidence() -> ParamSpec {
    ParamSpec::number("confidence", 0.95).range(0.5, 0.9999)
}
pub(super) fn correction() -> ParamSpec {
    ParamSpec::choice("correction", &["holm", "bonferroni", "sidak", "fdr", "none"])
}
pub(super) fn columns() -> ParamSpec {
    ParamSpec::text("columns", "")
}
pub(super) fn standardize() -> ParamSpec {
    ParamSpec::switch("standardize", true)
}
pub(super) fn seed() -> ParamSpec {
    ParamSpec::integer("seed", 0).range(0.0, 1_000_000.0)
}
