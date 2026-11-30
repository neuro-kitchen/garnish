//! Garnish's built-in operations described to `kitchen-contract` ([`specs`]) and run over
//! [`Table`]s ([`execute`]).
//!
//! Every op has three parts that travel together: its contract (`OpSpec`: ports and parameters),
//! its [`Kind`] (what question it answers, for the guide: [`guide`]) and its explainer
//! ([`doc`]: Markdown shipped with the op, the same text the app, the docs and an agent show).
//!
//! | Kind | Ops |
//! |---|---|
//! | describe, normality | describe, shapiro_wilk, ks_normal |
//! | compare two | ttest, mann_whitney, ks_two; paired: ttest_paired, wilcoxon; one sample: ttest_one |
//! | compare many | anova, welch_anova, kruskal, anova_two_way; repeated: anova_rm |
//! | pairs (post hoc) | pairwise, tukey_hsd, dunn |
//! | relationship, models | correlation, linear_regression, poly_fit, curve_fit |
//! | survival | kaplan_meier, log_rank |
//! | clusters | kmeans, emeans, gmm, hdbscan, density_peaks, kde_merge |
//! | reductions | pca, ppca, ica |
//! | figures | plot |
//!
//! Clusters and reductions keep the table's rows: one label (or score) per row, missing where a
//! row had a missing value, so their output can join the table as derived columns.

use std::collections::BTreeMap;

use garnish_core::compute::{ComputeTarget, ComputeTask};
use garnish_core::{ColumnData, Table};
use garnish_model::PortType;
use kitchen_contract::{OpSpec, ParamSpec, ParamValue, PortSpec};

mod exec;
pub mod guide;
pub mod roles;

pub use exec::execute;

/// Output produced by running a garnish op.
pub enum OpOutput {
    Table(Table),
    Figure { svg: String, spec_json: String },
}

/// What question an op answers: the guide picks ops by it, and a provider (statsmodels, R)
/// offers ops of the same kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// Centre and spread.
    Describe,
    /// Whether values are normal.
    Normality,
    /// Two independent groups.
    CompareTwo,
    /// Two paired measurements.
    ComparePaired,
    /// One sample against a value.
    CompareOne,
    /// Two or more independent groups.
    CompareMany,
    /// Conditions measured on the same subjects.
    CompareRepeated,
    /// Two factors.
    CompareFactorial,
    /// Which pairs differ, after an omnibus test.
    PostHoc,
    /// Two numeric measures together.
    Relationship,
    /// A curve or line through x and y.
    Model,
    /// Time to an event.
    Survival,
    /// Groups of rows.
    Cluster,
    /// Fewer columns that keep the variation.
    Reduce,
    /// A figure.
    Figure,
}

impl Kind {
    /// Its group in the Analysis pane.
    pub fn group(self) -> &'static str {
        match self {
            Kind::Describe | Kind::Normality => "Describe",
            Kind::CompareTwo
            | Kind::ComparePaired
            | Kind::CompareOne
            | Kind::CompareMany
            | Kind::CompareRepeated
            | Kind::CompareFactorial
            | Kind::PostHoc => "Tests",
            Kind::Relationship | Kind::Model | Kind::Survival => "Models",
            Kind::Cluster => "Clusters",
            Kind::Reduce => "Reductions",
            Kind::Figure => "Figures",
        }
    }
}

/// One op: its contract, its kind, its explainer.
pub struct OpDef {
    pub spec: OpSpec,
    pub kind: Kind,
    pub doc: &'static str,
}

fn def(
    id: &str,
    title: &str,
    kind: Kind,
    summary: &str,
    out: PortType,
    params: Vec<ParamSpec>,
    doc: &'static str,
) -> OpDef {
    let mut s = OpSpec::new(id, title).family(kind.group()).summary(summary);
    s.inputs = vec![PortSpec::new("table", PortType::Table.name())];
    s.outputs = vec![PortSpec::new("result", out.name())];
    s.params = params;
    OpDef { spec: s, kind, doc }
}

fn value() -> ParamSpec {
    ParamSpec::text("value", "value")
}
fn by(default: &str) -> ParamSpec {
    ParamSpec::text("by", default)
}
fn alternative() -> ParamSpec {
    ParamSpec::choice("alternative", &["two-sided", "less", "greater"])
}
fn confidence() -> ParamSpec {
    ParamSpec::number("confidence", 0.95).range(0.5, 0.9999)
}
fn correction() -> ParamSpec {
    ParamSpec::choice("correction", &["holm", "bonferroni", "sidak", "fdr", "none"])
}
fn columns() -> ParamSpec {
    ParamSpec::text("columns", "")
}
fn standardize() -> ParamSpec {
    ParamSpec::switch("standardize", true)
}
fn seed() -> ParamSpec {
    ParamSpec::integer("seed", 0).range(0.0, 1_000_000.0)
}

/// Every built-in op.
pub fn defs() -> Vec<OpDef> {
    use Kind::*;
    let t = PortType::Table;
    vec![
        def(
            "garnish:describe",
            "Describe",
            Describe,
            "Count, mean, SD, SEM, CI, median and quartiles, overall or per group",
            t,
            vec![value(), by(""), confidence()],
            include_str!("../docs/describe.md"),
        ),
        def(
            "garnish:shapiro_wilk",
            "Shapiro–Wilk",
            Normality,
            "Whether the values (per group) could be normal",
            t,
            vec![value(), by("")],
            include_str!("../docs/shapiro_wilk.md"),
        ),
        def(
            "garnish:ks_normal",
            "Kolmogorov–Smirnov (normal)",
            Normality,
            "Whether the values follow a normal distribution",
            t,
            vec![value()],
            include_str!("../docs/ks_normal.md"),
        ),
        def(
            "garnish:ttest",
            "t-test",
            CompareTwo,
            "Two groups' means (Welch by default, Student with equal variances)",
            t,
            vec![value(), by("group"), ParamSpec::switch("equal_var", false), alternative(), confidence()],
            include_str!("../docs/ttest.md"),
        ),
        def(
            "garnish:mann_whitney",
            "Mann–Whitney U",
            CompareTwo,
            "Two groups by ranks",
            t,
            vec![value(), by("group"), alternative(), ParamSpec::switch("exact", false)],
            include_str!("../docs/mann_whitney.md"),
        ),
        def(
            "garnish:ks_two",
            "Kolmogorov–Smirnov (two samples)",
            CompareTwo,
            "Whether two groups have the same distribution",
            t,
            vec![value(), by("group")],
            include_str!("../docs/ks_two.md"),
        ),
        def(
            "garnish:ttest_paired",
            "Paired t-test",
            ComparePaired,
            "Mean of the differences of two paired columns",
            t,
            vec![ParamSpec::text("x", "before"), ParamSpec::text("y", "after"), alternative(), confidence()],
            include_str!("../docs/ttest_paired.md"),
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
            include_str!("../docs/wilcoxon.md"),
        ),
        def(
            "garnish:ttest_one",
            "One-sample t-test",
            CompareOne,
            "A mean against a given value",
            t,
            vec![value(), ParamSpec::number("mu", 0.0), alternative(), confidence()],
            include_str!("../docs/ttest_one.md"),
        ),
        def(
            "garnish:anova",
            "One-way ANOVA",
            CompareMany,
            "Group means, equal variances",
            t,
            vec![value(), by("group")],
            include_str!("../docs/anova.md"),
        ),
        def(
            "garnish:welch_anova",
            "Welch's ANOVA",
            CompareMany,
            "Group means, variances may differ",
            t,
            vec![value(), by("group")],
            include_str!("../docs/welch_anova.md"),
        ),
        def(
            "garnish:kruskal",
            "Kruskal–Wallis",
            CompareMany,
            "Groups by ranks",
            t,
            vec![value(), by("group")],
            include_str!("../docs/kruskal.md"),
        ),
        def(
            "garnish:anova_two_way",
            "Two-way ANOVA",
            CompareFactorial,
            "Two factors and their interaction",
            t,
            vec![value(), ParamSpec::text("a", "factor_a"), ParamSpec::text("b", "factor_b")],
            include_str!("../docs/anova_two_way.md"),
        ),
        def(
            "garnish:anova_rm",
            "Repeated-measures ANOVA",
            CompareRepeated,
            "Conditions measured on the same subjects (long table)",
            t,
            vec![value(), ParamSpec::text("subject", "subject"), ParamSpec::text("condition", "condition")],
            include_str!("../docs/anova_rm.md"),
        ),
        def(
            "garnish:pairwise",
            "Pairwise tests",
            PostHoc,
            "Every pair of groups, p-values adjusted",
            t,
            vec![value(), by("group"), ParamSpec::switch("rank", false), correction()],
            include_str!("../docs/pairwise.md"),
        ),
        def(
            "garnish:tukey_hsd",
            "Tukey HSD",
            PostHoc,
            "Pairs of means after an ANOVA",
            t,
            vec![value(), by("group")],
            include_str!("../docs/tukey_hsd.md"),
        ),
        def(
            "garnish:dunn",
            "Dunn",
            PostHoc,
            "Pairs by ranks after Kruskal–Wallis",
            t,
            vec![value(), by("group"), correction()],
            include_str!("../docs/dunn.md"),
        ),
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
            include_str!("../docs/correlation.md"),
        ),
        def(
            "garnish:linear_regression",
            "Linear regression",
            Model,
            "Slope, intercept, R² and the slope's test",
            t,
            vec![ParamSpec::text("x", "x"), ParamSpec::text("y", "y")],
            include_str!("../docs/linear_regression.md"),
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
            include_str!("../docs/poly_fit.md"),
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
            include_str!("../docs/curve_fit.md"),
        ),
        def(
            "garnish:kaplan_meier",
            "Kaplan–Meier",
            Survival,
            "Survival over time, per group",
            t,
            vec![ParamSpec::text("time", "time"), ParamSpec::text("event", "event"), by(""), confidence()],
            include_str!("../docs/kaplan_meier.md"),
        ),
        def(
            "garnish:log_rank",
            "Log-rank test",
            Survival,
            "Whether two survival curves differ",
            t,
            vec![ParamSpec::text("time", "time"), ParamSpec::text("event", "event"), by("group")],
            include_str!("../docs/log_rank.md"),
        ),
        def(
            "garnish:kmeans",
            "k-means",
            Cluster,
            "k round clusters (GPU or CPU)",
            t,
            vec![columns(), ParamSpec::integer("k", 3).range(1.0, 256.0), standardize(), seed()],
            include_str!("../docs/kmeans.md"),
        ),
        def(
            "garnish:emeans",
            "E-Means",
            Cluster,
            "k clusters by mini-batch epochs, with revival (GPU or CPU)",
            t,
            vec![
                columns(),
                ParamSpec::integer("k", 3).range(1.0, 4096.0),
                ParamSpec::number("epochs", 1.0).range(0.1, 100.0),
                standardize(),
                seed(),
            ],
            include_str!("../docs/emeans.md"),
        ),
        def(
            "garnish:gmm",
            "Gaussian mixture",
            Cluster,
            "Gaussian components, k chosen by BIC (GPU or CPU)",
            t,
            vec![
                columns(),
                ParamSpec::integer("k_min", 1).range(1.0, 64.0),
                ParamSpec::integer("k_max", 6).range(1.0, 64.0),
                standardize(),
            ],
            include_str!("../docs/gmm.md"),
        ),
        def(
            "garnish:hdbscan",
            "HDBSCAN",
            Cluster,
            "Dense clusters of any shape, noise left out (GPU or CPU)",
            t,
            vec![columns(), ParamSpec::integer("min_cluster_size", 5).range(2.0, 10_000.0), standardize()],
            include_str!("../docs/hdbscan.md"),
        ),
        def(
            "garnish:density_peaks",
            "Density peaks",
            Cluster,
            "Centres dense and far from denser points",
            t,
            vec![
                columns(),
                ParamSpec::integer("k", 3).range(1.0, 256.0),
                ParamSpec::number("cutoff", 1.0).range(1e-6, 1e6),
                standardize(),
            ],
            include_str!("../docs/density_peaks.md"),
        ),
        def(
            "garnish:kde_merge",
            "KDE merge",
            Cluster,
            "k-means over-clustering merged where no density dip separates",
            t,
            vec![
                columns(),
                ParamSpec::integer("initial_k", 12).range(2.0, 512.0),
                ParamSpec::number("dip_threshold", 1.5).range(0.0, 100.0),
                ParamSpec::integer("min_cluster_size", 5).range(1.0, 100_000.0),
                standardize(),
            ],
            include_str!("../docs/kde_merge.md"),
        ),
        def(
            "garnish:pca",
            "PCA",
            Reduce,
            "Principal components of numeric columns (GPU or CPU)",
            t,
            vec![columns(), ParamSpec::integer("components", 2).range(1.0, 64.0), standardize()],
            include_str!("../docs/pca.md"),
        ),
        def(
            "garnish:ppca",
            "Probabilistic PCA",
            Reduce,
            "PCA with a noise model (GPU or CPU)",
            t,
            vec![columns(), ParamSpec::integer("components", 2).range(1.0, 64.0), standardize()],
            include_str!("../docs/ppca.md"),
        ),
        def(
            "garnish:ica",
            "ICA",
            Reduce,
            "Independent components, FastICA (GPU or CPU)",
            t,
            vec![
                columns(),
                ParamSpec::integer("components", 2).range(1.0, 64.0),
                ParamSpec::choice("contrast", &["logcosh", "cube", "skew"]),
                standardize(),
            ],
            include_str!("../docs/ica.md"),
        ),
        def(
            "garnish:plot",
            "Figure",
            Figure,
            "Render a figure spec to SVG",
            PortType::Figure,
            vec![ParamSpec::text("spec", "")],
            include_str!("../docs/plot.md"),
        ),
    ]
}

/// Every built-in op as `kitchen-contract` specs.
pub fn specs() -> Vec<OpSpec> {
    defs().into_iter().map(|d| d.spec).collect()
}

/// The kind of op `id`.
pub fn kind(id: &str) -> Option<Kind> {
    defs().into_iter().find(|d| d.spec.id == id).map(|d| d.kind)
}

/// The explainer of op `id` (Markdown).
pub fn doc(id: &str) -> Option<&'static str> {
    defs().into_iter().find(|d| d.spec.id == id).map(|d| d.doc)
}

// ---------------------------------------------------------------------------------------------
// Parameters
// ---------------------------------------------------------------------------------------------

pub(crate) fn str_param<'a>(params: &'a BTreeMap<String, ParamValue>, key: &str, default: &'a str) -> &'a str {
    match params.get(key) {
        Some(ParamValue::Text(s)) => s.as_str(),
        _ => default,
    }
}

pub(crate) fn f64_param(params: &BTreeMap<String, ParamValue>, key: &str, default: f64) -> f64 {
    params.get(key).and_then(ParamValue::as_f64).unwrap_or(default)
}

pub(crate) fn i64_param(params: &BTreeMap<String, ParamValue>, key: &str, default: i64) -> i64 {
    match params.get(key) {
        Some(ParamValue::Integer(v)) => *v,
        Some(ParamValue::Number(v)) => *v as i64,
        _ => default,
    }
}

pub(crate) fn bool_param(params: &BTreeMap<String, ParamValue>, key: &str, default: bool) -> bool {
    match params.get(key) {
        Some(ParamValue::Switch(b)) => *b,
        _ => default,
    }
}

pub(crate) fn parse_list(s: &str) -> Vec<&str> {
    s.split(',').map(str::trim).filter(|c| !c.is_empty()).collect()
}

/// The rows a matrix op uses: the chosen numeric columns (all numeric ones when none are named),
/// as `[rows, cols]` `f32`, only rows with every value present; standardised per column when
/// asked. Also which table rows they are.
pub(crate) struct Matrix {
    pub data: Vec<f32>,
    pub rows: usize,
    pub cols: usize,
    /// For every matrix row, its row in the table.
    pub at: Vec<usize>,
    /// The table's rows.
    pub height: usize,
}

pub(crate) fn matrix(table: &Table, params: &BTreeMap<String, ParamValue>) -> Result<Matrix, String> {
    let named = parse_list(str_param(params, "columns", ""));
    let names: Vec<String> = if named.is_empty() {
        table.names().into_iter().filter(|n| table.is_numeric(n)).collect()
    } else {
        named.iter().map(|s| s.to_string()).collect()
    };
    if names.is_empty() {
        return Err("no numeric columns to use".into());
    }
    let cols: Vec<Vec<Option<f64>>> =
        names.iter().map(|n| table.values(n).map_err(|e| e.to_string())).collect::<Result<_, _>>()?;
    let height = table.height();
    let at: Vec<usize> = (0..height).filter(|&r| cols.iter().all(|c| c[r].is_some())).collect();
    if at.len() < 2 {
        return Err(format!("only {} complete row(s) in {}", at.len(), names.join(", ")));
    }
    let mut scale: Vec<(f64, f64)> = vec![(0.0, 1.0); names.len()];
    if bool_param(params, "standardize", true) {
        for (j, c) in cols.iter().enumerate() {
            let v: Vec<f64> = at.iter().map(|&r| c[r].unwrap_or_default()).collect();
            let m = v.iter().sum::<f64>() / v.len() as f64;
            let sd = (v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / (v.len() as f64 - 1.0).max(1.0)).sqrt();
            scale[j] = (m, if sd > 0.0 { sd } else { 1.0 });
        }
    }
    let mut data = Vec::with_capacity(at.len() * names.len());
    for &r in &at {
        for (j, c) in cols.iter().enumerate() {
            data.push(((c[r].unwrap_or_default() - scale[j].0) / scale[j].1) as f32);
        }
    }
    Ok(Matrix { data, rows: at.len(), cols: names.len(), at, height })
}

impl Matrix {
    /// The data feature-major (`[cols, rows]`), as the linear-algebra models take it.
    pub fn feature_major(&self) -> Vec<f32> {
        let mut out = vec![0.0_f32; self.data.len()];
        for r in 0..self.rows {
            for c in 0..self.cols {
                out[c * self.rows + r] = self.data[r * self.cols + c];
            }
        }
        out
    }

    /// A column of the table's height from one value per matrix row (missing elsewhere).
    pub fn spread(&self, values: impl IntoIterator<Item = f64>) -> Vec<f64> {
        let mut out = vec![f64::NAN; self.height];
        for (r, v) in self.at.iter().zip(values) {
            out[*r] = v;
        }
        out
    }

    /// A one-column label table (`cluster`), the table's height; negative labels (noise) missing.
    pub fn labels(&self, labels: impl IntoIterator<Item = i64>) -> Result<Table, String> {
        let col = self.spread(labels.into_iter().map(|l| if l < 0 { f64::NAN } else { l as f64 }));
        Table::from_columns(vec![("cluster", ColumnData::F64(col))]).map_err(|e| e.to_string())
    }
}

pub(crate) struct DeviceClosure<F>(pub F);
impl<T, F: FnOnce(garnish_core::compute::cubecl::prelude::Client) -> T> ComputeTask for DeviceClosure<F> {
    type Output = T;
    fn run(self, client: garnish_core::compute::cubecl::prelude::Client) -> T {
        (self.0)(client)
    }
}

pub(crate) fn on_device<T>(
    target: ComputeTarget,
    f: impl FnOnce(garnish_core::compute::cubecl::prelude::Client) -> T,
) -> Result<T, String> {
    target.run(DeviceClosure(f)).map_err(|e| e.to_string())
}
