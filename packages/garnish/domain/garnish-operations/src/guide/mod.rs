//! The guide: from what a view shows (its mapping) and a quick look at the data (an
//! [`Assessment`]), which analyses fit, ranked, each with its reason and its follow-up. Plain data
//! in and out, so the app, the CLI and an agent get the same advice, and it is tested here.
//!
//! The rules, in short:
//!
//! | The view | Suggests |
//! |---|---|
//! | a numeric y alone | describe, Shapiro–Wilk; one-sample t |
//! | y by 2 groups | Welch t (normal), Mann–Whitney (not normal); KS two-sample |
//! | y by 3+ groups | ANOVA + Tukey (normal, equal spread), Welch ANOVA + pairwise Welch (normal, unequal), Kruskal–Wallis + Dunn (not normal) |
//! | y by groups, paired by a subject | repeated-measures ANOVA |
//! | y by two factors | two-way ANOVA |
//! | y against a numeric x | Pearson (normal) or Spearman, linear regression; polynomial, curve fit |
//! | time and event | Kaplan–Meier, log-rank (2 groups) |
//! | several numeric columns | PCA, k-means, Gaussian mixture, HDBSCAN, … |

mod checks;

pub use checks::{DataCheckItem, compute_data_checks};

use garnish_core::Table;
use garnish_ops::normality::shapiro_wilk;

/// A column as the view uses it.
#[derive(Debug, Clone, PartialEq)]
pub struct Var {
    /// Its name.
    pub name: String,
    /// Numbers (else categories).
    pub numeric: bool,
    /// Distinct values (the groups of a category).
    pub levels: usize,
}

/// What a view maps.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Mapping {
    /// The measure (y).
    pub y: Option<Var>,
    /// x: the groups (a category) or a second measure (numeric).
    pub x: Option<Var>,
    /// A second grouping (colour, facet): two factors.
    pub second: Option<Var>,
    /// The subject column pairing rows (repeated measures).
    pub pair_by: Option<String>,
    /// Numeric columns chosen for a multivariate view (clusters, reductions).
    pub columns: Vec<String>,
    /// A survival view: time and event columns.
    pub survival: Option<(String, String)>,
}

/// What a quick look at the data found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Assessment {
    /// Shapiro–Wilk p per group (or for the measure alone); `None` where it could not run.
    pub normality: Vec<(String, Option<f64>)>,
    /// Largest over smallest standard deviation across groups.
    pub spread_ratio: Option<f64>,
    /// The smallest group.
    pub min_n: usize,
}

impl Assessment {
    /// Every group could be normal (p ≥ .05), or the groups are large (≥ 30 each).
    pub fn normal_enough(&self) -> bool {
        self.min_n >= 30 || self.normality.iter().all(|(_, p)| p.is_none_or(|p| p >= 0.05))
    }

    /// The spreads are similar (largest SD under 1.5 × the smallest).
    pub fn equal_spread(&self) -> bool {
        self.spread_ratio.is_none_or(|r| r < 1.5)
    }
}

/// Looks at `y` (by `by`, when given): normality per group, spread ratio, smallest group.
pub fn assess(table: &Table, y: &str, by: &[&str]) -> Assessment {
    let groups: Vec<(String, Vec<f64>)> = if by.is_empty() {
        vec![(y.to_string(), table.values(y).unwrap_or_default().into_iter().flatten().collect())]
    } else {
        table.groups(y, by).map(|g| g.into_iter().map(|g| (g.label(), g.values)).collect()).unwrap_or_default()
    };
    let sd = |v: &[f64]| {
        let n = v.len() as f64;
        let m = v.iter().sum::<f64>() / n.max(1.0);
        (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (n - 1.0).max(1.0)).sqrt()
    };
    let sds: Vec<f64> = groups.iter().filter(|g| g.1.len() > 1).map(|g| sd(&g.1)).filter(|s| *s > 0.0).collect();
    let spread_ratio = (sds.len() > 1)
        .then(|| sds.iter().cloned().fold(f64::MIN, f64::max) / sds.iter().cloned().fold(f64::MAX, f64::min));
    Assessment {
        normality: groups.iter().map(|(l, v)| (l.clone(), shapiro_wilk(v).ok().map(|r| r.p_value))).collect(),
        spread_ratio,
        min_n: groups.iter().map(|g| g.1.len()).min().unwrap_or(0),
    }
}

/// One suggested analysis.
#[derive(Debug, Clone, PartialEq)]
pub struct Suggestion {
    /// The op.
    pub op: &'static str,
    /// Why it fits (or what it adds).
    pub reason: String,
    /// The best fit (one per question).
    pub primary: bool,
    /// What to run after it (post hoc).
    pub then: Option<&'static str>,
}

fn s(op: &'static str, reason: impl Into<String>, primary: bool, then: Option<&'static str>) -> Suggestion {
    Suggestion { op, reason: reason.into(), primary, then }
}

/// The analyses that fit `m`, best first.
pub fn suggest(m: &Mapping, a: &Assessment) -> Vec<Suggestion> {
    if let Some((_, _)) = &m.survival {
        let two = m.x.as_ref().is_some_and(|x| !x.numeric && x.levels == 2);
        let mut out = vec![s("garnish:kaplan_meier", "time to an event: the survival curve per group", true, None)];
        if two {
            out.push(s("garnish:log_rank", "two groups: whether their curves differ", false, None));
        }
        return out;
    }
    if m.columns.len() >= 2 {
        return vec![
            s(
                "garnish:pca",
                format!("{} numeric columns: the directions that keep most of their variation", m.columns.len()),
                true,
                None,
            ),
            s("garnish:kmeans", "groups of similar rows, round and of similar size", false, None),
            s("garnish:gmm", "groups of any shape, the number chosen by BIC", false, None),
            s("garnish:hdbscan", "dense groups of any shape, sparse rows left out", false, None),
            s("garnish:emeans", "k-means for large tables (mini-batch epochs)", false, None),
            s("garnish:density_peaks", "groups around dense centres", false, None),
            s("garnish:kde_merge", "over-cluster, then merge where no density dip separates", false, None),
            s("garnish:ica", "independent non-Gaussian sources", false, None),
            s("garnish:ppca", "PCA with a noise model", false, None),
        ];
    }
    let Some(y) = m.y.as_ref().filter(|y| y.numeric) else { return Vec::new() };
    let normal = a.normal_enough();
    let normal_why = if a.min_n >= 30 {
        "groups of 30 or more".to_string()
    } else if normal {
        "Shapiro–Wilk p ≥ .05 in every group".to_string()
    } else {
        "a group departs from normal (Shapiro–Wilk p < .05)".to_string()
    };
    match &m.x {
        None => vec![
            s("garnish:describe", format!("one measure ({}): its centre and spread", y.name), true, None),
            s("garnish:shapiro_wilk", "whether it could be normal", false, None),
            s("garnish:ttest_one", "whether its mean differs from a given value", false, None),
        ],
        Some(x) if x.numeric => {
            let mut out = vec![if normal {
                s(
                    "garnish:correlation",
                    format!("{} against {}: Pearson's r ({normal_why})", y.name, x.name),
                    true,
                    None,
                )
            } else {
                s(
                    "garnish:correlation",
                    format!("{} against {}: Spearman's ρ ({normal_why})", y.name, x.name),
                    true,
                    None,
                )
            }];
            out.push(s("garnish:linear_regression", "the line, its slope and R²", false, None));
            out.push(s("garnish:poly_fit", "a curved relation", false, None));
            out.push(s(
                "garnish:curve_fit",
                "dose–response (4PL), exponential, Gaussian or Michaelis–Menten",
                false,
                None,
            ));
            out
        }
        Some(x) => {
            if m.pair_by.is_some() {
                return vec![s(
                    "garnish:anova_rm",
                    format!("{} measured on the same subjects across {}", y.name, x.name),
                    true,
                    None,
                )];
            }
            if let Some(f) = m.second.as_ref().filter(|f| !f.numeric) {
                return vec![
                    s(
                        "garnish:anova_two_way",
                        format!("two factors, {} and {}, and their interaction", x.name, f.name),
                        true,
                        None,
                    ),
                    s("garnish:welch_anova", format!("{} alone", x.name), false, Some("garnish:pairwise")),
                ];
            }
            let spread_why = a.spread_ratio.map(|r| format!("largest SD {r:.2}× the smallest")).unwrap_or_default();
            if x.levels == 2 {
                let mut out = if normal {
                    vec![
                        s(
                            "garnish:ttest",
                            format!("2 groups, {normal_why}: Welch's t (no equal spread needed)"),
                            true,
                            None,
                        ),
                        s("garnish:mann_whitney", "the same question by ranks", false, None),
                    ]
                } else {
                    vec![
                        s("garnish:mann_whitney", format!("2 groups, {normal_why}: ranks"), true, None),
                        s("garnish:ttest", "Welch's t, if you trust the means", false, None),
                    ]
                };
                out.push(s("garnish:ks_two", "any difference in distribution, not only the centre", false, None));
                return out;
            }
            let mut out = match (normal, a.equal_spread()) {
                (true, true) => vec![s(
                    "garnish:anova",
                    format!("{} groups, {normal_why}, {spread_why}", x.levels),
                    true,
                    Some("garnish:tukey_hsd"),
                )],
                (true, false) => vec![s(
                    "garnish:welch_anova",
                    format!("{} groups, {normal_why}, but {spread_why}", x.levels),
                    true,
                    Some("garnish:pairwise"),
                )],
                (false, _) => vec![s(
                    "garnish:kruskal",
                    format!("{} groups, {normal_why}: ranks", x.levels),
                    true,
                    Some("garnish:dunn"),
                )],
            };
            for alt in ["garnish:anova", "garnish:welch_anova", "garnish:kruskal"] {
                if out[0].op != alt {
                    let then = match alt {
                        "garnish:anova" => "garnish:tukey_hsd",
                        "garnish:welch_anova" => "garnish:pairwise",
                        _ => "garnish:dunn",
                    };
                    out.push(s(alt, "instead", false, Some(then)));
                }
            }
            out
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cat(name: &str, levels: usize) -> Option<Var> {
        Some(Var { name: name.into(), numeric: false, levels })
    }
    fn num(name: &str) -> Option<Var> {
        Some(Var { name: name.into(), numeric: true, levels: 0 })
    }
    fn a(normal: bool, ratio: f64) -> Assessment {
        Assessment {
            normality: vec![("g".into(), Some(if normal { 0.4 } else { 0.01 }))],
            spread_ratio: Some(ratio),
            min_n: 10,
        }
    }

    #[test]
    fn groups_pick_the_test_and_its_follow_up_from_the_data() {
        let m = Mapping { y: num("v"), x: cat("g", 3), ..Default::default() };
        let first = |a: &Assessment| suggest(&m, a)[0].clone();
        assert_eq!((first(&a(true, 1.1)).op, first(&a(true, 1.1)).then), ("garnish:anova", Some("garnish:tukey_hsd")));
        assert_eq!(
            (first(&a(true, 2.0)).op, first(&a(true, 2.0)).then),
            ("garnish:welch_anova", Some("garnish:pairwise"))
        );
        assert_eq!((first(&a(false, 1.0)).op, first(&a(false, 1.0)).then), ("garnish:kruskal", Some("garnish:dunn")));
        let two = Mapping { y: num("v"), x: cat("g", 2), ..Default::default() };
        assert_eq!(suggest(&two, &a(true, 1.0))[0].op, "garnish:ttest");
        assert_eq!(suggest(&two, &a(false, 1.0))[0].op, "garnish:mann_whitney");
        // Every suggestion names an op that exists
        let all = crate::specs();
        for m in [
            m,
            two,
            Mapping { y: num("v"), x: num("w"), ..Default::default() },
            Mapping { columns: vec!["a".into(), "b".into()], ..Default::default() },
        ] {
            for s in suggest(&m, &a(true, 1.0)) {
                assert!(all.iter().any(|o| o.id == s.op), "{}", s.op);
                assert!(s.then.is_none_or(|t| all.iter().any(|o| o.id == t)));
            }
        }
    }

    #[test]
    fn large_groups_count_as_normal_enough() {
        let big = Assessment { normality: vec![("g".into(), Some(0.001))], spread_ratio: Some(1.0), min_n: 50 };
        assert!(big.normal_enough());
    }
}
