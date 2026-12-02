//! Comparing groups: two, paired, one sample, many, two factors, repeated measures.

use kitchen_contract::ParamSpec;

use super::params::*;
use super::{OpDef, def};
use crate::Kind::*;

pub(super) fn defs() -> Vec<OpDef> {
    let t = garnish_model::PortType::Table;
    vec![
        def(
            "garnish:ttest",
            "t-test",
            CompareTwo,
            "Two groups' means (Welch by default, Student with equal variances)",
            t,
            vec![value(), by("group"), ParamSpec::switch("equal_var", false), alternative(), confidence()],
            include_str!("../../docs/ttest.md"),
        ),
        def(
            "garnish:mann_whitney",
            "Mann–Whitney U",
            CompareTwo,
            "Two groups by ranks",
            t,
            vec![value(), by("group"), alternative(), ParamSpec::switch("exact", false)],
            include_str!("../../docs/mann_whitney.md"),
        ),
        def(
            "garnish:ks_two",
            "Kolmogorov–Smirnov (two samples)",
            CompareTwo,
            "Whether two groups have the same distribution",
            t,
            vec![value(), by("group")],
            include_str!("../../docs/ks_two.md"),
        ),
        def(
            "garnish:ttest_paired",
            "Paired t-test",
            ComparePaired,
            "Mean of the differences of two paired columns",
            t,
            vec![ParamSpec::text("x", "before"), ParamSpec::text("y", "after"), alternative(), confidence()],
            include_str!("../../docs/ttest_paired.md"),
        ),
        def(
            "garnish:wilcoxon",
            "Wilcoxon signed-rank",
            ComparePaired,
            "Two paired columns by ranks of their differences",
            t,
            vec![
                ParamSpec::text("x", "before"),
                ParamSpec::text("y", "after"),
                alternative(),
                ParamSpec::switch("exact", false),
            ],
            include_str!("../../docs/wilcoxon.md"),
        ),
        def(
            "garnish:ttest_one",
            "One-sample t-test",
            CompareOne,
            "A mean against a given value",
            t,
            vec![value(), ParamSpec::number("mu", 0.0), alternative(), confidence()],
            include_str!("../../docs/ttest_one.md"),
        ),
        def(
            "garnish:anova",
            "One-way ANOVA",
            CompareMany,
            "Group means, equal variances",
            t,
            vec![value(), by("group")],
            include_str!("../../docs/anova.md"),
        ),
        def(
            "garnish:welch_anova",
            "Welch's ANOVA",
            CompareMany,
            "Group means, variances may differ",
            t,
            vec![value(), by("group")],
            include_str!("../../docs/welch_anova.md"),
        ),
        def(
            "garnish:kruskal",
            "Kruskal–Wallis",
            CompareMany,
            "Groups by ranks",
            t,
            vec![value(), by("group")],
            include_str!("../../docs/kruskal.md"),
        ),
        def(
            "garnish:anova_two_way",
            "Two-way ANOVA",
            CompareFactorial,
            "Two factors and their interaction",
            t,
            vec![value(), ParamSpec::text("a", "factor_a"), ParamSpec::text("b", "factor_b")],
            include_str!("../../docs/anova_two_way.md"),
        ),
        def(
            "garnish:anova_rm",
            "Repeated-measures ANOVA",
            CompareRepeated,
            "Conditions measured on the same subjects (long table)",
            t,
            vec![value(), ParamSpec::text("subject", "subject"), ParamSpec::text("condition", "condition")],
            include_str!("../../docs/anova_rm.md"),
        ),
    ]
}
