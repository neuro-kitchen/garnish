//! Garnish's built-in operations described to `kitchen-contract` (`specs`) and executed over
//! [`Table`]s (`execute`).

use std::collections::BTreeMap;

use garnish_cluster::{HdbscanOptions, KMeansOptions, cluster_hdbscan, cluster_kmeans};
use garnish_core::compute::{ComputeTarget, ComputeTask};
use garnish_core::{ColumnData, Table};
use garnish_linalg::PcaModel;
use garnish_model::PortType;
use garnish_ops::corrections::Correction;
use garnish_ops::describe::{Describe, describe_table};
use garnish_ops::dist::Alternative;
use garnish_ops::normality::shapiro_wilk;
use garnish_ops::pairwise::{PairTest, Pairwise, pairwise_table};
use garnish_ops::posthoc::{dunn_table, tukey_hsd_table};
use garnish_ops::result::results_table;
use garnish_ops::{anova, correlation, nonparametric, ttest};
use garnish_plot::{Figure, render_svg};
use kitchen_contract::{OpSpec, ParamSpec, ParamValue, PortSpec};

/// Output produced by running a garnish op.
pub enum OpOutput {
    Table(Table),
    Figure { svg: String, spec_json: String },
}

fn op(id: &str, title: &str, family: &str, summary: &str, out: PortType, params: Vec<ParamSpec>) -> OpSpec {
    let mut s = OpSpec::new(id, title).family(family).summary(summary);
    s.inputs = vec![PortSpec::new("table", PortType::Table.name())];
    s.outputs = vec![PortSpec::new("result", out.name())];
    s.params = params;
    s
}

/// All built-in garnish operations as `kitchen-contract::OpSpec`s.
pub fn specs() -> Vec<OpSpec> {
    vec![
        op(
            "garnish:describe",
            "Describe",
            "Statistics",
            "Per-group n, mean, SD, SEM, CI, median, quartiles, min and max",
            PortType::Table,
            vec![
                ParamSpec::text("value", "value"),
                ParamSpec::text("by", ""),
                ParamSpec::number("confidence", 0.95).range(0.5, 0.9999),
            ],
        ),
        op(
            "garnish:ttest",
            "Two-sample t-test",
            "Statistics",
            "Welch's or Student's t-test comparing two groups",
            PortType::Stats,
            vec![
                ParamSpec::text("value", "value"),
                ParamSpec::text("by", "group"),
                ParamSpec::switch("equal_var", false),
                ParamSpec::choice("alternative", &["two-sided", "less", "greater"]),
                ParamSpec::number("confidence", 0.95).range(0.5, 0.9999),
            ],
        ),
        op(
            "garnish:anova",
            "One-way ANOVA",
            "Statistics",
            "One-way analysis of variance across two or more groups",
            PortType::Stats,
            vec![ParamSpec::text("value", "value"), ParamSpec::text("by", "group")],
        ),
        op(
            "garnish:kruskal",
            "Kruskal–Wallis",
            "Statistics",
            "Non-parametric rank ANOVA across two or more groups",
            PortType::Stats,
            vec![ParamSpec::text("value", "value"), ParamSpec::text("by", "group")],
        ),
        op(
            "garnish:mann_whitney",
            "Mann–Whitney U",
            "Statistics",
            "Non-parametric rank test comparing two groups",
            PortType::Stats,
            vec![
                ParamSpec::text("value", "value"),
                ParamSpec::text("by", "group"),
                ParamSpec::choice("alternative", &["two-sided", "less", "greater"]),
                ParamSpec::switch("exact", false),
            ],
        ),
        op(
            "garnish:pairwise",
            "Pairwise comparisons",
            "Statistics",
            "All group pairs with multiple-comparison p-value correction",
            PortType::Stats,
            vec![
                ParamSpec::text("value", "value"),
                ParamSpec::text("by", "group"),
                ParamSpec::switch("rank", false),
                ParamSpec::choice("correction", &["holm", "bonferroni", "sidak", "fdr", "none"]),
            ],
        ),
        op(
            "garnish:tukey_hsd",
            "Tukey HSD",
            "Post-hoc",
            "Tukey–Kramer studentized range post-hoc comparisons",
            PortType::Stats,
            vec![ParamSpec::text("value", "value"), ParamSpec::text("by", "group")],
        ),
        op(
            "garnish:dunn",
            "Dunn's test",
            "Post-hoc",
            "Non-parametric post-hoc pairwise rank-sum comparisons",
            PortType::Stats,
            vec![
                ParamSpec::text("value", "value"),
                ParamSpec::text("by", "group"),
                ParamSpec::choice("correction", &["holm", "bonferroni", "sidak", "fdr", "none"]),
            ],
        ),
        op(
            "garnish:shapiro_wilk",
            "Shapiro–Wilk normality",
            "Diagnostics",
            "Test whether a column departs from normality",
            PortType::Stats,
            vec![ParamSpec::text("value", "value")],
        ),
        op(
            "garnish:correlation",
            "Correlation",
            "Statistics",
            "Pearson or Spearman correlation between two numeric columns",
            PortType::Stats,
            vec![
                ParamSpec::text("x", "x"),
                ParamSpec::text("y", "y"),
                ParamSpec::choice("method", &["pearson", "spearman"]),
            ],
        ),
        op(
            "garnish:pca",
            "PCA",
            "Dimensionality reduction",
            "Principal Component Analysis over numeric columns (CubeCL GPU/CPU)",
            PortType::Table,
            vec![
                ParamSpec::text("columns", ""),
                ParamSpec::integer("components", 2).range(1.0, 64.0),
            ],
        ),
        op(
            "garnish:kmeans",
            "K-Means",
            "Clustering",
            "K-Means clustering over numeric columns (CubeCL GPU/CPU)",
            PortType::Table,
            vec![
                ParamSpec::text("columns", ""),
                ParamSpec::integer("k", 3).range(1.0, 256.0),
                ParamSpec::integer("seed", 0).range(0.0, 1_000_000.0),
            ],
        ),
        op(
            "garnish:hdbscan",
            "HDBSCAN",
            "Clustering",
            "Density-based hierarchical clustering over numeric columns (CubeCL GPU/CPU)",
            PortType::Table,
            vec![
                ParamSpec::text("columns", ""),
                ParamSpec::integer("min_cluster_size", 5).range(2.0, 10_000.0),
            ],
        ),
        op(
            "garnish:plot",
            "Figure",
            "Figures",
            "Render a plot-json grammar-of-graphics Figure spec to SVG",
            PortType::Figure,
            vec![ParamSpec::text("spec", "")],
        ),
    ]
}

fn str_param<'a>(params: &'a BTreeMap<String, ParamValue>, key: &str, default: &'a str) -> &'a str {
    match params.get(key) {
        Some(ParamValue::Text(s)) => s.as_str(),
        _ => default,
    }
}

fn f64_param(params: &BTreeMap<String, ParamValue>, key: &str, default: f64) -> f64 {
    params.get(key).and_then(ParamValue::as_f64).unwrap_or(default)
}

fn i64_param(params: &BTreeMap<String, ParamValue>, key: &str, default: i64) -> i64 {
    match params.get(key) {
        Some(ParamValue::Integer(v)) => *v,
        Some(ParamValue::Number(v)) => *v as i64,
        _ => default,
    }
}

fn bool_param(params: &BTreeMap<String, ParamValue>, key: &str, default: bool) -> bool {
    match params.get(key) {
        Some(ParamValue::Switch(b)) => *b,
        _ => default,
    }
}

fn parse_list(s: &str) -> Vec<&str> {
    s.split(',').map(str::trim).filter(|c| !c.is_empty()).collect()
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

/// Extract a dense `[n_rows, n_cols]` `f32` matrix from selected numeric columns (or all numeric
/// columns if `cols` is empty).
fn extract_matrix(table: &Table, cols: &[&str]) -> Result<(Vec<f32>, usize, usize), String> {
    let names: Vec<String> = if cols.is_empty() {
        table.names().into_iter().filter(|n| table.values(n).is_ok()).collect()
    } else {
        cols.iter().map(|s| s.to_string()).collect()
    };
    if names.is_empty() {
        return Err("no numeric columns found".into());
    }
    let col_vecs: Vec<Vec<Option<f64>>> =
        names.iter().map(|n| table.values(n).map_err(|e| e.to_string())).collect::<Result<_, _>>()?;
    let n_rows = table.height();
    let n_cols = names.len();
    let mut data = Vec::with_capacity(n_rows * n_cols);
    for r in 0..n_rows {
        for c in 0..n_cols {
            let v = col_vecs[c][r].ok_or_else(|| format!("missing numeric value at row {r}, column {}", names[c]))?;
            data.push(v as f32);
        }
    }
    Ok((data, n_rows, n_cols))
}

struct DeviceClosure<F>(F);
impl<T, F: FnOnce(garnish_core::compute::cubecl::prelude::Client) -> T> ComputeTask for DeviceClosure<F> {
    type Output = T;
    fn run(self, client: garnish_core::compute::cubecl::prelude::Client) -> T {
        (self.0)(client)
    }
}

/// Execute a built-in garnish op `op_id` on `table`.
pub fn execute(
    op_id: &str,
    params: &BTreeMap<String, ParamValue>,
    table: &Table,
    target: ComputeTarget,
) -> Result<OpOutput, String> {
    match op_id {
        "garnish:describe" => {
            let value = str_param(params, "value", "value");
            let by = parse_list(str_param(params, "by", ""));
            let confidence = f64_param(params, "confidence", 0.95);
            let out = describe_table(table, value, &by, Describe { confidence }).map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(out))
        }
        "garnish:ttest" => {
            let value = str_param(params, "value", "value");
            let by = parse_list(str_param(params, "by", "group"));
            let equal_var = bool_param(params, "equal_var", false);
            let alternative = parse_alt(str_param(params, "alternative", "two-sided"));
            let confidence = f64_param(params, "confidence", 0.95);
            let groups = table.groups(value, &by).map_err(|e| e.to_string())?;
            if groups.len() != 2 {
                return Err(format!("t-test needs 2 groups, got {}", groups.len()));
            }
            let res = ttest::two_sample(
                &groups[0].values,
                &groups[1].values,
                equal_var,
                ttest::TTest { alternative, confidence },
            )
            .map_err(|e| e.to_string())?;
            let label = format!("{} vs {}", groups[0].label(), groups[1].label());
            Ok(OpOutput::Table(results_table(&[(label, res)]).map_err(|e| e.to_string())?))
        }
        "garnish:anova" => {
            let value = str_param(params, "value", "value");
            let by = parse_list(str_param(params, "by", "group"));
            let res = anova::one_way_table(table, value, &by).map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(results_table(&[(value.to_string(), res)]).map_err(|e| e.to_string())?))
        }
        "garnish:kruskal" => {
            let value = str_param(params, "value", "value");
            let by = parse_list(str_param(params, "by", "group"));
            let groups = table.groups(value, &by).map_err(|e| e.to_string())?;
            let slices: Vec<&[f64]> = groups.iter().map(|g| g.values.as_slice()).collect();
            let res = nonparametric::kruskal_wallis(&slices).map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(results_table(&[(value.to_string(), res)]).map_err(|e| e.to_string())?))
        }
        "garnish:mann_whitney" => {
            let value = str_param(params, "value", "value");
            let by = parse_list(str_param(params, "by", "group"));
            let alternative = parse_alt(str_param(params, "alternative", "two-sided"));
            let exact = bool_param(params, "exact", false);
            let groups = table.groups(value, &by).map_err(|e| e.to_string())?;
            if groups.len() != 2 {
                return Err(format!("Mann–Whitney needs 2 groups, got {}", groups.len()));
            }
            let res = if exact {
                nonparametric::mann_whitney_exact(&groups[0].values, &groups[1].values, alternative)
            } else {
                nonparametric::mann_whitney(&groups[0].values, &groups[1].values, alternative)
            }
            .map_err(|e| e.to_string())?;
            let label = format!("{} vs {}", groups[0].label(), groups[1].label());
            Ok(OpOutput::Table(results_table(&[(label, res)]).map_err(|e| e.to_string())?))
        }
        "garnish:pairwise" => {
            let value = str_param(params, "value", "value");
            let by = parse_list(str_param(params, "by", "group"));
            let test = if bool_param(params, "rank", false) { PairTest::MannWhitney } else { PairTest::Welch };
            let correction = parse_corr(str_param(params, "correction", "holm"));
            let out = pairwise_table(table, value, &by, Pairwise { test, correction }).map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(out))
        }
        "garnish:tukey_hsd" => {
            let value = str_param(params, "value", "value");
            let by = parse_list(str_param(params, "by", "group"));
            let out = tukey_hsd_table(table, value, &by).map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(out))
        }
        "garnish:dunn" => {
            let value = str_param(params, "value", "value");
            let by = parse_list(str_param(params, "by", "group"));
            let correction = parse_corr(str_param(params, "correction", "holm"));
            let out = dunn_table(table, value, &by, correction).map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(out))
        }
        "garnish:shapiro_wilk" => {
            let value = str_param(params, "value", "value");
            let vals: Vec<f64> = table.values(value).map_err(|e| e.to_string())?.into_iter().flatten().collect();
            let res = shapiro_wilk(&vals).map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(results_table(&[(value.to_string(), res)]).map_err(|e| e.to_string())?))
        }
        "garnish:correlation" => {
            let x_col = str_param(params, "x", "x");
            let y_col = str_param(params, "y", "y");
            let method = str_param(params, "method", "pearson");
            let xv = table.values(x_col).map_err(|e| e.to_string())?;
            let yv = table.values(y_col).map_err(|e| e.to_string())?;
            let (xs, ys): (Vec<f64>, Vec<f64>) =
                xv.into_iter().zip(yv).filter_map(|(a, b)| Some((a?, b?))).unzip();
            let res = match method {
                "spearman" => correlation::spearman(&xs, &ys, Alternative::TwoSided),
                _ => correlation::pearson(&xs, &ys, Alternative::TwoSided, 0.95),
            }
            .map_err(|e| e.to_string())?;
            Ok(OpOutput::Table(
                results_table(&[(format!("{x_col} vs {y_col}"), res)]).map_err(|e| e.to_string())?,
            ))
        }
        "garnish:pca" => {
            let cols = parse_list(str_param(params, "columns", ""));
            let k = i64_param(params, "components", 2).max(1) as usize;
            let (data, n_rows, n_cols) = extract_matrix(table, &cols)?;
            let k = k.min(n_cols);
            // PcaModel expects channel-major [features, samples]
            let mut feat_major = vec![0.0_f32; n_cols * n_rows];
            for r in 0..n_rows {
                for c in 0..n_cols {
                    feat_major[c * n_rows + r] = data[r * n_cols + c];
                }
            }
            let projected = target
                .run(DeviceClosure(move |client| {
                    let model = PcaModel::fit::<f32>(&client, &feat_major, n_cols, n_rows, k);
                    model.project_cpu(&feat_major, n_cols, n_rows)
                }))
                .map_err(|e| e.to_string())?;
            let mut out_cols = Vec::with_capacity(k);
            for comp in 0..k {
                let col: Vec<f64> = (0..n_rows).map(|r| projected[comp * n_rows + r] as f64).collect();
                out_cols.push((format!("PC{}", comp + 1), ColumnData::F64(col)));
            }
            let refs: Vec<(&str, ColumnData)> = out_cols.iter().map(|(n, d)| (n.as_str(), d.clone())).collect();
            Ok(OpOutput::Table(Table::from_columns(refs).map_err(|e| e.to_string())?))
        }
        "garnish:kmeans" => {
            let cols = parse_list(str_param(params, "columns", ""));
            let k = i64_param(params, "k", 3).max(1) as usize;
            let seed = i64_param(params, "seed", 0).max(0) as u64;
            let (data, n_rows, n_cols) = extract_matrix(table, &cols)?;
            let res = target
                .run(DeviceClosure(move |client| {
                    cluster_kmeans(&client, &data, n_rows, n_cols, k, &KMeansOptions { seed, ..Default::default() })
                }))
                .map_err(|e| e.to_string())?;
            let labels: Vec<u64> = res.labels.into_iter().map(|l| l as u64).collect();
            Ok(OpOutput::Table(
                Table::from_columns(vec![("cluster", ColumnData::U64(labels))]).map_err(|e| e.to_string())?,
            ))
        }
        "garnish:hdbscan" => {
            let cols = parse_list(str_param(params, "columns", ""));
            let min_cluster_size = i64_param(params, "min_cluster_size", 5).max(2) as usize;
            let (data, n_rows, n_cols) = extract_matrix(table, &cols)?;
            let labels = target
                .run(DeviceClosure(move |client| {
                    cluster_hdbscan(
                        &client,
                        &data,
                        n_rows,
                        n_cols,
                        &HdbscanOptions { min_cluster_size, ..Default::default() },
                    )
                }))
                .map_err(|e| e.to_string())?;
            let labels_f64: Vec<f64> = labels.into_iter().map(|l| l as f64).collect();
            Ok(OpOutput::Table(
                Table::from_columns(vec![("cluster", ColumnData::F64(labels_f64))]).map_err(|e| e.to_string())?,
            ))
        }
        "garnish:plot" => {
            let spec_str = str_param(params, "spec", "");
            let figure: Figure =
                serde_json::from_str(spec_str).map_err(|e| format!("invalid figure spec JSON: {e}"))?;
            let svg = render_svg(&figure, table).map_err(|e| e.to_string())?;
            Ok(OpOutput::Figure { svg, spec_json: spec_str.to_string() })
        }
        other => Err(format!("unknown garnish op `{other}`")),
    }
}
