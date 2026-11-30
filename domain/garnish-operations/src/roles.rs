//! What each op compares and how it is drawn: the inputs a person chooses (by role: a numeric
//! measure, a grouping, two paired columns, a list of measures) and the plots that show its
//! question. The Statistics workspace draws its input fields and its plots from these.

/// What kind of column an input takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColumnKind {
    /// A numeric column.
    Numeric,
    /// A categorical column (any number of levels).
    Categorical,
    /// A categorical column with exactly two levels.
    TwoLevels,
    /// Several numeric columns.
    NumericList,
    /// Any column.
    Any,
}

/// One input of an op: the parameter it fills, its name for people, its column kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputRole {
    /// The op's parameter (`value`, `by`, `x`, …).
    pub param: &'static str,
    /// Its name in the panel ("Dependent variable").
    pub label: &'static str,
    pub kind: ColumnKind,
    /// May stay empty.
    pub optional: bool,
}

const fn role(param: &'static str, label: &'static str, kind: ColumnKind) -> InputRole {
    InputRole { param, label, kind, optional: false }
}

const fn optional(param: &'static str, label: &'static str, kind: ColumnKind) -> InputRole {
    InputRole { param, label, kind, optional: true }
}

use ColumnKind::*;

/// The inputs of op `id`, in the order they are asked.
pub fn inputs(id: &str) -> Vec<InputRole> {
    match id.trim_start_matches("garnish:") {
        "describe" | "shapiro_wilk" => vec![role("value", "Measure", Numeric), optional("by", "Grouped by", Categorical)],
        "ks_normal" | "ttest_one" => vec![role("value", "Measure", Numeric)],
        "ttest" | "mann_whitney" | "ks_two" => vec![role("value", "Dependent variable", Numeric), role("by", "Groups (2)", TwoLevels)],
        "ttest_paired" | "wilcoxon" => vec![role("x", "First measurement", Numeric), role("y", "Second measurement", Numeric)],
        "anova" | "welch_anova" | "kruskal" | "pairwise" | "tukey_hsd" | "dunn" => {
            vec![role("value", "Dependent variable", Numeric), role("by", "Factor (groups)", Categorical)]
        }
        "anova_two_way" => vec![role("value", "Dependent variable", Numeric), role("a", "Factor A", Categorical), role("b", "Factor B", Categorical)],
        "anova_rm" => vec![role("value", "Dependent variable", Numeric), role("subject", "Subject", Any), role("condition", "Condition", Categorical)],
        "correlation" => vec![role("x", "Variable X", Numeric), role("y", "Variable Y", Numeric)],
        "linear_regression" | "poly_fit" | "curve_fit" => vec![role("x", "Predictor (x)", Numeric), role("y", "Outcome (y)", Numeric)],
        "kaplan_meier" => vec![role("time", "Time", Numeric), role("event", "Event (1 = happened)", Any), optional("by", "Groups", Categorical)],
        "log_rank" => vec![role("time", "Time", Numeric), role("event", "Event (1 = happened)", Any), role("by", "Groups (2)", TwoLevels)],
        "kmeans" | "emeans" | "gmm" | "hdbscan" | "density_peaks" | "kde_merge" | "pca" | "ppca" | "ica" => {
            vec![role("columns", "Measures", NumericList)]
        }
        _ => Vec::new(),
    }
}

/// The plots that show op `id`'s question, best first (`box`, `violin`, `strip`, `bar`,
/// `histogram`, `scatter`, `line`). Empty: its plot comes from its result (survival curves).
pub fn plots(id: &str) -> Vec<&'static str> {
    match id.trim_start_matches("garnish:") {
        "ttest" | "mann_whitney" | "ks_two" | "anova" | "welch_anova" | "kruskal" | "pairwise" | "tukey_hsd" | "dunn" | "anova_two_way"
        | "anova_rm" => vec!["box", "violin", "strip", "bar"],
        "describe" | "shapiro_wilk" | "ks_normal" | "ttest_one" => vec!["histogram", "box", "violin", "strip"],
        "ttest_paired" | "wilcoxon" | "correlation" | "linear_regression" | "poly_fit" | "curve_fit" => vec!["scatter", "line"],
        "kmeans" | "emeans" | "gmm" | "hdbscan" | "density_peaks" | "kde_merge" | "pca" | "ppca" | "ica" => vec!["scatter"],
        _ => Vec::new(),
    }
}

/// The groups the Statistics workspace lists ops under, in order, with the ops of each.
pub fn groups() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        ("Compare groups", vec!["garnish:ttest", "garnish:mann_whitney", "garnish:anova", "garnish:welch_anova", "garnish:kruskal", "garnish:anova_two_way", "garnish:ks_two"]),
        ("Pairs (post hoc)", vec!["garnish:tukey_hsd", "garnish:pairwise", "garnish:dunn"]),
        ("Paired / repeated", vec!["garnish:ttest_paired", "garnish:wilcoxon", "garnish:anova_rm"]),
        ("Relationship", vec!["garnish:correlation", "garnish:linear_regression", "garnish:poly_fit", "garnish:curve_fit"]),
        ("Distribution", vec!["garnish:describe", "garnish:shapiro_wilk", "garnish:ks_normal", "garnish:ttest_one"]),
        ("Survival", vec!["garnish:kaplan_meier", "garnish:log_rank"]),
        ("Multivariate", vec!["garnish:pca", "garnish:ppca", "garnish:ica", "garnish:kmeans", "garnish:emeans", "garnish:gmm", "garnish:hdbscan", "garnish:density_peaks", "garnish:kde_merge"]),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_listed_op_exists_and_has_inputs() {
        let all = crate::specs();
        for (_, ops) in groups() {
            for id in ops {
                let spec = all.iter().find(|s| s.id == id).unwrap_or_else(|| panic!("{id} is not an op"));
                let roles = inputs(id);
                assert!(!roles.is_empty(), "{id} has no inputs");
                for r in roles {
                    assert!(spec.params.iter().any(|p| p.name == r.param), "{id}: {} is not a parameter", r.param);
                }
            }
        }
    }
}
