//! Running each op on a table.

use std::collections::BTreeMap;

use garnish_cluster::{
    DensityPeaksOptions, EMeansOptions, HdbscanOptions, KMeansOptions, KdeMergeOptions, cluster_density_peaks,
    cluster_emeans, cluster_gmm_bic, cluster_hdbscan, cluster_kde_merge, cluster_kmeans,
};
use garnish_core::compute::ComputeTarget;
use garnish_core::{ColumnData, Table};
use garnish_linalg::{FastIcaModel, IcaContrast, PcaModel, PpcaModel};
use garnish_ops::corrections::Correction;
use garnish_ops::curve_fit::{CurveFitOptions, CurveModel, curve_fit_model, poly_fit};
use garnish_ops::describe::{Describe, describe_table};
use garnish_ops::dist::Alternative;
use garnish_ops::normality::{ks_1samp_normal, ks_2samp, shapiro_wilk};
use garnish_ops::pairwise::{PairTest, Pairwise, pairwise_table};
use garnish_ops::posthoc::{dunn_table, tukey_hsd_table};
use garnish_ops::result::{TestResult, results_table};
use garnish_ops::survival::{kaplan_meier, log_rank};
use garnish_ops::{anova, correlation, nonparametric, ttest};
use garnish_plot::{Figure, render_svg};
use kitchen_contract::ParamValue;

use crate::{OpOutput, bool_param, f64_param, i64_param, matrix, on_device, parse_list, str_param};

type Params = BTreeMap<String, ParamValue>;

fn err(e: impl ToString) -> String {
    e.to_string()
}

fn parse_alt(s: &str) -> Alternative {
    match s {
        "less" => Alternative::Less,
        "greater" => Alternative::Greater,
        _ => Alternative::TwoSided,
    }
}

fn parse_corr(s: &str) -> Correction {
    match s {
        "none" => Correction::None,
        "bonferroni" => Correction::Bonferroni,
        "sidak" => Correction::Sidak,
        "fdr" => Correction::BenjaminiHochberg,
        _ => Correction::Holm,
    }
}

fn rows(results: &[(String, TestResult)]) -> Result<OpOutput, String> {
    Ok(OpOutput::Table(results_table(results).map_err(err)?))
}

fn table(cols: Vec<(&str, ColumnData)>) -> Result<OpOutput, String> {
    Ok(OpOutput::Table(Table::from_columns(cols).map_err(err)?))
}

/// Two groups of `value` by `by`, exactly two.
fn two_groups(t: &Table, p: &Params, what: &str) -> Result<(String, Vec<f64>, Vec<f64>), String> {
    let by = parse_list(str_param(p, "by", "group"));
    let groups = t.groups(str_param(p, "value", "value"), &by).map_err(err)?;
    if groups.len() != 2 {
        return Err(format!("{what} needs exactly 2 groups, the table has {}", groups.len()));
    }
    Ok((format!("{} vs {}", groups[0].label(), groups[1].label()), groups[0].values.clone(), groups[1].values.clone()))
}

/// Two paired columns `x`, `y` (rows with both).
fn paired_columns(t: &Table, p: &Params) -> Result<(String, Vec<f64>, Vec<f64>), String> {
    let (x, y) = (str_param(p, "x", "before"), str_param(p, "y", "after"));
    let (xv, yv) = (t.values(x).map_err(err)?, t.values(y).map_err(err)?);
    let (a, b): (Vec<f64>, Vec<f64>) = xv.into_iter().zip(yv).filter_map(|(a, b)| Some((a?, b?))).unzip();
    Ok((format!("{x} vs {y}"), a, b))
}

/// Events as true/false: a number other than 0, or text like `1`, `true`, `yes`, `dead`, `event`.
fn events(t: &Table, col: &str) -> Result<Vec<Option<bool>>, String> {
    if t.is_numeric(col) {
        return Ok(t.values(col).map_err(err)?.into_iter().map(|v| v.map(|x| x != 0.0)).collect());
    }
    Ok(t.labels(col)
        .map_err(err)?
        .into_iter()
        .map(|s| match s.trim().to_ascii_lowercase().as_str() {
            "" => None,
            "1" | "true" | "yes" | "y" | "event" | "dead" | "died" => Some(true),
            _ => Some(false),
        })
        .collect())
}

/// Survival rows (time, event, group label).
fn survival_rows(t: &Table, p: &Params) -> Result<Vec<(f64, bool, String)>, String> {
    let times = t.values(str_param(p, "time", "time")).map_err(err)?;
    let ev = events(t, str_param(p, "event", "event"))?;
    let by = parse_list(str_param(p, "by", ""));
    let keys: Vec<Vec<String>> = by.iter().map(|c| t.labels(c).map_err(err)).collect::<Result<_, _>>()?;
    Ok((0..times.len())
        .filter_map(|r| {
            let label = keys.iter().map(|k| k[r].clone()).collect::<Vec<_>>().join(" / ");
            Some((times[r]?, ev[r]?, label))
        })
        .collect())
}

/// Execute a built-in garnish op `op_id` on `table`.
pub fn execute(op_id: &str, p: &Params, t: &Table, target: ComputeTarget) -> Result<OpOutput, String> {
    let value = || str_param(p, "value", "value");
    let groups_by = |default: &'static str| parse_list(str_param(p, "by", default));
    match op_id {
        // ---- describe, normality ----
        "garnish:describe" => {
            let out =
                describe_table(t, value(), &groups_by(""), Describe { confidence: f64_param(p, "confidence", 0.95) })
                    .map_err(err)?;
            Ok(OpOutput::Table(out))
        }
        "garnish:shapiro_wilk" => {
            let by = groups_by("");
            if by.is_empty() {
                let v: Vec<f64> = t.values(value()).map_err(err)?.into_iter().flatten().collect();
                return rows(&[(value().to_string(), shapiro_wilk(&v).map_err(err)?)]);
            }
            let groups = t.groups(value(), &by).map_err(err)?;
            let results = groups
                .iter()
                .map(|g| Ok((g.label(), shapiro_wilk(&g.values).map_err(err)?)))
                .collect::<Result<Vec<_>, String>>()?;
            rows(&results)
        }
        "garnish:ks_normal" => {
            let v: Vec<f64> = t.values(value()).map_err(err)?.into_iter().flatten().collect();
            rows(&[(value().to_string(), ks_1samp_normal(&v, None, None).map_err(err)?)])
        }
        // ---- two groups ----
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
        // ---- many groups ----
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
        // ---- pairs ----
        "garnish:pairwise" => {
            let test = if bool_param(p, "rank", false) { PairTest::MannWhitney } else { PairTest::Welch };
            let correction = parse_corr(str_param(p, "correction", "holm"));
            Ok(OpOutput::Table(
                pairwise_table(t, value(), &groups_by("group"), Pairwise { test, correction }).map_err(err)?,
            ))
        }
        "garnish:tukey_hsd" => Ok(OpOutput::Table(tukey_hsd_table(t, value(), &groups_by("group")).map_err(err)?)),
        "garnish:dunn" => Ok(OpOutput::Table(
            dunn_table(t, value(), &groups_by("group"), parse_corr(str_param(p, "correction", "holm"))).map_err(err)?,
        )),
        // ---- relationship, models ----
        "garnish:correlation" | "garnish:linear_regression" | "garnish:poly_fit" | "garnish:curve_fit" => {
            let (xc, yc) = (str_param(p, "x", "x"), str_param(p, "y", "y"));
            let (xv, yv) = (t.values(xc).map_err(err)?, t.values(yc).map_err(err)?);
            let (xs, ys): (Vec<f64>, Vec<f64>) = xv.into_iter().zip(yv).filter_map(|(a, b)| Some((a?, b?))).unzip();
            match op_id {
                "garnish:correlation" => {
                    let r = match str_param(p, "method", "pearson") {
                        "spearman" => correlation::spearman(&xs, &ys, Alternative::TwoSided),
                        _ => correlation::pearson(&xs, &ys, Alternative::TwoSided, 0.95),
                    };
                    rows(&[(format!("{xc} vs {yc}"), r.map_err(err)?)])
                }
                "garnish:linear_regression" => {
                    let r = correlation::linear_regression(&xs, &ys).map_err(err)?;
                    table(vec![
                        ("slope", ColumnData::F64(vec![r.slope])),
                        ("intercept", ColumnData::F64(vec![r.intercept])),
                        ("slope_se", ColumnData::F64(vec![r.slope_se])),
                        ("intercept_se", ColumnData::F64(vec![r.intercept_se])),
                        ("r", ColumnData::F64(vec![r.r])),
                        ("r_squared", ColumnData::F64(vec![r.r_squared])),
                        ("p_value", ColumnData::F64(vec![r.p_value])),
                        ("n", ColumnData::F64(vec![r.n as f64])),
                    ])
                }
                "garnish:poly_fit" => {
                    let degree = i64_param(p, "degree", 2).clamp(1, 10) as usize;
                    let fit = poly_fit(&xs, &ys, degree).map_err(err)?;
                    fit_table((0..=degree).map(|d| format!("x^{d}")).collect(), &fit)
                }
                _ => {
                    let (model, names, initial) = curve_start(str_param(p, "model", "sigmoid_4pl"), &xs, &ys);
                    let fit = curve_fit_model(&xs, &ys, model, &initial, CurveFitOptions::default()).map_err(err)?;
                    fit_table(names.into_iter().map(String::from).collect(), &fit)
                }
            }
        }
        // ---- survival ----
        "garnish:kaplan_meier" => {
            let data = survival_rows(t, p)?;
            let mut labels: Vec<String> = Vec::new();
            for (_, _, l) in &data {
                if !labels.contains(l) {
                    labels.push(l.clone());
                }
            }
            let conf = f64_param(p, "confidence", 0.95);
            let (mut group, mut time, mut at_risk, mut ev, mut cens, mut surv, mut lo, mut hi) =
                (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
            for l in &labels {
                let (ts, es): (Vec<f64>, Vec<bool>) = data.iter().filter(|r| &r.2 == l).map(|r| (r.0, r.1)).unzip();
                let km = kaplan_meier(&ts, &es, conf).map_err(err)?;
                for pt in km.points {
                    group.push(l.clone());
                    time.push(pt.time);
                    at_risk.push(pt.at_risk as f64);
                    ev.push(pt.events as f64);
                    cens.push(pt.censored as f64);
                    surv.push(pt.survival);
                    lo.push(pt.ci_low);
                    hi.push(pt.ci_high);
                }
            }
            table(vec![
                ("group", ColumnData::Text(group)),
                ("time", ColumnData::F64(time)),
                ("at_risk", ColumnData::F64(at_risk)),
                ("events", ColumnData::F64(ev)),
                ("censored", ColumnData::F64(cens)),
                ("survival", ColumnData::F64(surv)),
                ("ci_low", ColumnData::F64(lo)),
                ("ci_high", ColumnData::F64(hi)),
            ])
        }
        "garnish:log_rank" => {
            let data = survival_rows(t, p)?;
            let mut labels: Vec<String> = Vec::new();
            for (_, _, l) in &data {
                if !labels.contains(l) {
                    labels.push(l.clone());
                }
            }
            if labels.len() != 2 {
                return Err(format!("the log-rank test needs exactly 2 groups, the table has {}", labels.len()));
            }
            let split =
                |l: &str| -> (Vec<f64>, Vec<bool>) { data.iter().filter(|r| r.2 == l).map(|r| (r.0, r.1)).unzip() };
            let ((ta, ea), (tb, eb)) = (split(&labels[0]), split(&labels[1]));
            rows(&[(format!("{} vs {}", labels[0], labels[1]), log_rank(&ta, &ea, &tb, &eb).map_err(err)?)])
        }
        // ---- clusters ----
        "garnish:kmeans" => {
            let m = matrix(t, p)?;
            let (k, seed) = (i64_param(p, "k", 3).max(1) as usize, i64_param(p, "seed", 0).max(0) as u64);
            let (data, n, d) = (m.data.clone(), m.rows, m.cols);
            let res = on_device(target, move |c| {
                cluster_kmeans(&c, &data, n, d, k.min(n), &KMeansOptions { seed, ..Default::default() })
            })?;
            Ok(OpOutput::Table(m.labels(res.labels.into_iter().map(|l| l as i64))?))
        }
        "garnish:emeans" => {
            let m = matrix(t, p)?;
            let k = i64_param(p, "k", 3).max(1) as usize;
            let options = EMeansOptions {
                epochs: f64_param(p, "epochs", 1.0),
                seed: i64_param(p, "seed", 0).max(0) as u64,
                ..Default::default()
            };
            let (data, n, d) = (m.data.clone(), m.rows, m.cols);
            let res = on_device(target, move |c| cluster_emeans(&c, &data, n, d, k.min(n), &options))?;
            Ok(OpOutput::Table(m.labels(res.kmeans.labels.into_iter().map(|l| l as i64))?))
        }
        "garnish:gmm" => {
            let m = matrix(t, p)?;
            let k_min = i64_param(p, "k_min", 1).max(1) as usize;
            let k_max = (i64_param(p, "k_max", 6).max(1) as usize).max(k_min);
            let (data, n, d) = (m.data.clone(), m.rows, m.cols);
            let res = on_device(target, move |c| cluster_gmm_bic(&c, &data, n, d, k_min, k_max.min(n)))?;
            Ok(OpOutput::Table(m.labels(res.labels.into_iter().map(i64::from))?))
        }
        "garnish:hdbscan" => {
            let m = matrix(t, p)?;
            let min_cluster_size = i64_param(p, "min_cluster_size", 5).max(2) as usize;
            let (data, n, d) = (m.data.clone(), m.rows, m.cols);
            let labels = on_device(target, move |c| {
                cluster_hdbscan(&c, &data, n, d, &HdbscanOptions { min_cluster_size, ..Default::default() })
            })?;
            Ok(OpOutput::Table(m.labels(labels.into_iter().map(i64::from))?))
        }
        "garnish:density_peaks" => {
            let m = matrix(t, p)?;
            let options =
                DensityPeaksOptions::new(f64_param(p, "cutoff", 1.0) as f32, i64_param(p, "k", 3).max(1) as usize);
            let res = cluster_density_peaks(&m.data, m.rows, m.cols, &options);
            Ok(OpOutput::Table(m.labels(res.labels.into_iter().map(|l| l as i64))?))
        }
        "garnish:kde_merge" => {
            let m = matrix(t, p)?;
            let mut options = KdeMergeOptions::new(i64_param(p, "initial_k", 12).max(2) as usize);
            options.dip_threshold = f64_param(p, "dip_threshold", 1.5) as f32;
            options.min_cluster_size = i64_param(p, "min_cluster_size", 5).max(1) as usize;
            let res = cluster_kde_merge(&m.data, m.rows, m.cols, &options);
            Ok(OpOutput::Table(m.labels(res.labels.into_iter().map(i64::from))?))
        }
        // ---- reductions ----
        "garnish:pca" | "garnish:ppca" | "garnish:ica" => {
            let m = matrix(t, p)?;
            let k = (i64_param(p, "components", 2).max(1) as usize).min(m.cols);
            let fm = m.feature_major();
            let (n, d) = (m.rows, m.cols);
            let (prefix, scores) = match op_id {
                "garnish:pca" => {
                    ("PC", on_device(target, move |c| PcaModel::fit::<f32>(&c, &fm, d, n, k).project_cpu(&fm, d, n))?)
                }
                "garnish:ppca" => {
                    ("PPC", on_device(target, move |c| PpcaModel::fit::<f32>(&c, &fm, d, n, k).project_cpu(&fm, d, n))?)
                }
                _ => {
                    let contrast = match str_param(p, "contrast", "logcosh") {
                        "cube" => IcaContrast::Cube,
                        "skew" => IcaContrast::Skew,
                        _ => IcaContrast::LogCosh,
                    };
                    (
                        "IC",
                        on_device(target, move |c| {
                            FastIcaModel::fit::<f32>(&c, &fm, d, n, k, contrast, 400, 1e-4).transform_cpu(&fm, d, n)
                        })?,
                    )
                }
            };
            let comps = scores.len() / n.max(1);
            let named: Vec<(String, ColumnData)> = (0..comps.min(k))
                .map(|j| {
                    (format!("{prefix}{}", j + 1), ColumnData::F64(m.spread((0..n).map(|r| scores[j * n + r] as f64))))
                })
                .collect();
            table(named.iter().map(|(a, b)| (a.as_str(), b.clone())).collect())
        }
        // ---- figures ----
        "garnish:plot" => {
            let spec = str_param(p, "spec", "");
            let figure: Figure = serde_json::from_str(spec).map_err(|e| format!("invalid figure spec JSON: {e}"))?;
            let svg = render_svg(&figure, t).map_err(err)?;
            Ok(OpOutput::Figure { svg, spec_json: spec.to_string() })
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}

/// A table's column as data (for re-building a table with extra columns).
fn column_of(t: &Table, name: &str) -> ColumnData {
    if t.is_numeric(name) {
        ColumnData::F64(t.values(name).unwrap_or_default().into_iter().map(|v| v.unwrap_or(f64::NAN)).collect())
    } else {
        ColumnData::Text(t.labels(name).unwrap_or_default())
    }
}

/// A fit's parameters with their standard errors, and its quality.
fn fit_table(names: Vec<String>, fit: &garnish_ops::curve_fit::FitResult) -> Result<OpOutput, String> {
    let n = fit.params.len();
    table(vec![
        ("parameter", ColumnData::Text(names.into_iter().take(n).collect())),
        ("estimate", ColumnData::F64(fit.params.clone())),
        ("se", ColumnData::F64(fit.param_se.clone())),
        ("r_squared", ColumnData::F64(vec![fit.r_squared; n])),
        ("rmse", ColumnData::F64(vec![fit.rmse; n])),
        ("converged", ColumnData::F64(vec![if fit.converged { 1.0 } else { 0.0 }; n])),
    ])
}

/// A curve model, its parameters' names and starting values read off the data.
fn curve_start(model: &str, xs: &[f64], ys: &[f64]) -> (CurveModel, Vec<&'static str>, Vec<f64>) {
    let (ymin, ymax) = ys.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &y| (a.min(y), b.max(y)));
    let mut sx = xs.to_vec();
    sx.sort_by(f64::total_cmp);
    let xmid = sx.get(sx.len() / 2).copied().unwrap_or(1.0);
    let xspread = (sx.last().copied().unwrap_or(1.0) - sx.first().copied().unwrap_or(0.0)).abs().max(1e-9);
    let x_at_max = xs.iter().zip(ys).max_by(|a, b| a.1.total_cmp(b.1)).map(|p| *p.0).unwrap_or(xmid);
    match model {
        "exponential" => {
            (CurveModel::Exponential, vec!["a", "b", "c"], vec![(ymax - ymin).max(1e-9), 1.0 / xspread, ymin])
        }
        "gaussian" => {
            (CurveModel::Gaussian, vec!["a", "mu", "sigma", "c"], vec![ymax - ymin, x_at_max, xspread / 4.0, ymin])
        }
        "michaelis_menten" => (CurveModel::MichaelisMenten, vec!["v_max", "k_m"], vec![ymax, xmid.abs().max(1e-9)]),
        _ => {
            (CurveModel::Sigmoid4Pl, vec!["bottom", "top", "ec50", "hill"], vec![ymin, ymax, xmid.abs().max(1e-9), 1.0])
        }
    }
}
