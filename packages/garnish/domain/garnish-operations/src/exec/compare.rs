//! Comparing groups: two, paired, one sample, many (one-way, Welch, ranks).

use garnish_core::{ColumnData, Table};
use garnish_ops::normality::ks_2samp;
use garnish_ops::result::results_table;
use garnish_ops::{anova, nonparametric, ttest};

use super::common::{Params, column_of, err, paired_columns, parse_alt, rows, table, two_groups};
use crate::OpOutput;
use crate::params::{bool_param, f64_param, parse_list, str_param};

/// The ops of this file.
pub(super) const OPS: &[&str] = &[
    "garnish:ttest",
    "garnish:mann_whitney",
    "garnish:ks_two",
    "garnish:ttest_paired",
    "garnish:wilcoxon",
    "garnish:ttest_one",
    "garnish:anova",
    "garnish:welch_anova",
    "garnish:kruskal",
    "garnish:anova_two_way",
    "garnish:anova_rm",
];

pub(super) fn run(op_id: &str, p: &Params, t: &Table) -> Result<OpOutput, String> {
    let value = || str_param(p, "value", "value");
    let groups_by = |default: &'static str| parse_list(str_param(p, "by", default));
    match op_id {
        "garnish:ttest" => {
            let (label, a, b) = two_groups(t, p, "a t-test")?;
            let settings = ttest::TTest {
                alternative: parse_alt(str_param(p, "alternative", "two-sided")),
                confidence: f64_param(p, "confidence", 0.95),
            };
            rows(&[(label, ttest::two_sample(&a, &b, bool_param(p, "equal_var", false), settings).map_err(err)?)])
        }
        "garnish:mann_whitney" => {
            let (label, a, b) = two_groups(t, p, "Mann–Whitney")?;
            let alt = parse_alt(str_param(p, "alternative", "two-sided"));
            let r = if bool_param(p, "exact", false) {
                nonparametric::mann_whitney_exact(&a, &b, alt)
            } else {
                nonparametric::mann_whitney(&a, &b, alt)
            };
            rows(&[(label, r.map_err(err)?)])
        }
        "garnish:ks_two" => {
            let (label, a, b) = two_groups(t, p, "a two-sample Kolmogorov–Smirnov test")?;
            rows(&[(label, ks_2samp(&a, &b).map_err(err)?)])
        }
        "garnish:ttest_paired" => {
            let (label, a, b) = paired_columns(t, p)?;
            let settings = ttest::TTest {
                alternative: parse_alt(str_param(p, "alternative", "two-sided")),
                confidence: f64_param(p, "confidence", 0.95),
            };
            rows(&[(label, ttest::paired(&a, &b, settings).map_err(err)?)])
        }
        "garnish:wilcoxon" => {
            let (label, a, b) = paired_columns(t, p)?;
            let alt = parse_alt(str_param(p, "alternative", "two-sided"));
            let r = if bool_param(p, "exact", false) {
                nonparametric::wilcoxon_exact(&a, &b, alt)
            } else {
                nonparametric::wilcoxon(&a, &b, alt)
            };
            rows(&[(label, r.map_err(err)?)])
        }
        "garnish:ttest_one" => {
            let v: Vec<f64> = t.values(value()).map_err(err)?.into_iter().flatten().collect();
            let settings = ttest::TTest {
                alternative: parse_alt(str_param(p, "alternative", "two-sided")),
                confidence: f64_param(p, "confidence", 0.95),
            };
            rows(&[(value().to_string(), ttest::one_sample(&v, f64_param(p, "mu", 0.0), settings).map_err(err)?)])
        }
        "garnish:anova" => {
            rows(&[(value().to_string(), anova::one_way_table(t, value(), &groups_by("group")).map_err(err)?)])
        }
        "garnish:welch_anova" => {
            rows(&[(value().to_string(), anova::welch_table(t, value(), &groups_by("group")).map_err(err)?)])
        }
        "garnish:kruskal" => {
            let groups = t.groups(value(), &groups_by("group")).map_err(err)?;
            let slices: Vec<&[f64]> = groups.iter().map(|g| g.values.as_slice()).collect();
            rows(&[(value().to_string(), nonparametric::kruskal_wallis(&slices).map_err(err)?)])
        }
        "garnish:anova_two_way" => {
            let (a, b) = (str_param(p, "a", "factor_a"), str_param(p, "b", "factor_b"));
            let (la, lb, v) = (t.labels(a).map_err(err)?, t.labels(b).map_err(err)?, t.values(value()).map_err(err)?);
            let mut levels_a: Vec<String> = Vec::new();
            let mut levels_b: Vec<String> = Vec::new();
            for r in 0..v.len() {
                if !levels_a.contains(&la[r]) {
                    levels_a.push(la[r].clone());
                }
                if !levels_b.contains(&lb[r]) {
                    levels_b.push(lb[r].clone());
                }
            }
            let mut cells = vec![vec![Vec::<f64>::new(); levels_b.len()]; levels_a.len()];
            for r in 0..v.len() {
                if let Some(x) = v[r] {
                    let i = levels_a.iter().position(|l| *l == la[r]).unwrap_or(0);
                    let j = levels_b.iter().position(|l| *l == lb[r]).unwrap_or(0);
                    cells[i][j].push(x);
                }
            }
            let inner: Vec<Vec<&[f64]>> = cells.iter().map(|row| row.iter().map(|c| c.as_slice()).collect()).collect();
            let refs: Vec<&[&[f64]]> = inner.iter().map(|r| r.as_slice()).collect();
            let res = anova::two_way(&refs).map_err(err)?;
            rows(&[
                (a.to_string(), res.factor_a),
                (b.to_string(), res.factor_b),
                (format!("{a} × {b}"), res.interaction),
            ])
        }
        "garnish:anova_rm" => {
            let (s, c) = (str_param(p, "subject", "subject"), str_param(p, "condition", "condition"));
            let (ls, lc, v) = (t.labels(s).map_err(err)?, t.labels(c).map_err(err)?, t.values(value()).map_err(err)?);
            let mut subjects: Vec<String> = Vec::new();
            let mut conditions: Vec<String> = Vec::new();
            for r in 0..v.len() {
                if !subjects.contains(&ls[r]) {
                    subjects.push(ls[r].clone());
                }
                if !conditions.contains(&lc[r]) {
                    conditions.push(lc[r].clone());
                }
            }
            let mut grid = vec![vec![None::<f64>; conditions.len()]; subjects.len()];
            for r in 0..v.len() {
                let i = subjects.iter().position(|x| *x == ls[r]).unwrap_or(0);
                let j = conditions.iter().position(|x| *x == lc[r]).unwrap_or(0);
                grid[i][j] = v[r];
            }
            let complete: Vec<Vec<f64>> =
                grid.into_iter().filter_map(|row| row.into_iter().collect::<Option<Vec<f64>>>()).collect();
            if complete.len() < 2 {
                return Err(format!("repeated measures need at least 2 subjects measured in every {c}"));
            }
            let refs: Vec<&[f64]> = complete.iter().map(|r| r.as_slice()).collect();
            let (res, epsilon) = anova::repeated_measures(&refs).map_err(err)?;
            let out = results_table(&[(value().to_string(), res)]).map_err(err)?;
            let mut cols: Vec<(String, ColumnData)> =
                out.names().into_iter().map(|n| (n.clone(), column_of(&out, &n))).collect();
            cols.push(("gg_epsilon".into(), ColumnData::F64(vec![epsilon])));
            cols.push(("subjects".into(), ColumnData::F64(vec![complete.len() as f64])));
            table(cols.iter().map(|(n, d)| (n.as_str(), d.clone())).collect())
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}
