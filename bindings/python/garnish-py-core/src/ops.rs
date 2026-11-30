//! `garnish.ops`: the statistics, from Python. Values are any sequence of numbers (lists, NumPy
//! arrays); non-finite values are left out. Results are dictionaries: the same fields as Rust's
//! `TestResult` (statistic, df, p_value, estimate, ci, effect, n). Every parameter's default is in
//! the signature (the stub shows it).

use garnish::cluster::{HdbscanOptions, KMeansOptions, cluster_hdbscan, cluster_kmeans};
use garnish::core::compute::{ComputeTarget, ComputeTask};
use garnish::linalg::PcaModel;
use garnish::ops::corrections::{Correction, adjust};
use garnish::ops::correlation::{linear_regression, pearson, spearman};
use garnish::ops::curve_fit::poly_fit as poly_fit_ops;
use garnish::ops::describe::{Describe, summarize};
use garnish::ops::dist::Alternative;
use garnish::ops::normality::{ks_1samp_normal as ks1_ops, ks_2samp as ks2_ops, shapiro_wilk};
use garnish::ops::posthoc::{dunn as dunn_ops, tukey_hsd as tukey_ops};
use garnish::ops::result::TestResult;
use garnish::ops::survival::{kaplan_meier as km_ops, log_rank as log_rank_ops};
use garnish::ops::{anova as anova_ops, nonparametric, ttest};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyDict;
use pyo3_stub_gen::derive::gen_stub_pyfunction;

fn finite(values: Vec<f64>) -> Vec<f64> {
    values.into_iter().filter(|v| v.is_finite()).collect()
}

fn error(e: impl std::fmt::Display) -> PyErr {
    PyValueError::new_err(e.to_string())
}

fn alternative(name: &str) -> PyResult<Alternative> {
    match name {
        "two-sided" | "two_sided" => Ok(Alternative::TwoSided),
        "less" => Ok(Alternative::Less),
        "greater" => Ok(Alternative::Greater),
        other => Err(PyValueError::new_err(format!("alternative {other:?}: two-sided, less or greater"))),
    }
}

/// A test's result as a dictionary.
fn result_dict<'py>(py: Python<'py>, r: &TestResult) -> PyResult<Bound<'py, PyDict>> {
    let d = PyDict::new(py);
    d.set_item("test", &r.test)?;
    d.set_item("statistic_name", &r.statistic_name)?;
    d.set_item("statistic", r.statistic)?;
    d.set_item("df", r.df)?;
    d.set_item("df2", r.df2)?;
    d.set_item("p_value", r.p_value)?;
    d.set_item("p_adjusted", r.p_adjusted)?;
    d.set_item("estimate", r.estimate)?;
    d.set_item("ci", r.ci)?;
    d.set_item("effect", r.effect.clone())?;
    d.set_item("n", r.n.clone())?;
    Ok(d)
}

/// n, mean, sd, sem, the mean's confidence interval, median, quartiles, min and max.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (values, *, confidence = 0.95))]
pub fn describe<'py>(py: Python<'py>, values: Vec<f64>, confidence: f64) -> PyResult<Bound<'py, PyDict>> {
    let total = values.len();
    let values = finite(values);
    let s = summarize(&values, total - values.len(), Describe { confidence }).map_err(error)?;
    let d = PyDict::new(py);
    for (key, value) in [
        ("mean", s.mean),
        ("sd", s.sd),
        ("sem", s.sem),
        ("ci_low", s.ci_low),
        ("ci_high", s.ci_high),
        ("median", s.median),
        ("q1", s.q1),
        ("q3", s.q3),
        ("min", s.min),
        ("max", s.max),
    ] {
        d.set_item(key, value)?;
    }
    d.set_item("n", s.n)?;
    d.set_item("missing", s.missing)?;
    Ok(d)
}

/// Two-sample t-test: Welch's (default) or Student's (`equal_var=True`), as SciPy's `ttest_ind`.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (a, b, *, equal_var = false, alternative = "two-sided", confidence = 0.95))]
pub fn ttest_ind<'py>(
    py: Python<'py>,
    a: Vec<f64>,
    b: Vec<f64>,
    equal_var: bool,
    alternative: &str,
    confidence: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let settings = ttest::TTest { alternative: self::alternative(alternative)?, confidence };
    result_dict(py, &ttest::two_sample(&finite(a), &finite(b), equal_var, settings).map_err(error)?)
}

/// Paired t-test of `a` − `b`, as SciPy's `ttest_rel` (pairs with a missing value are an error).
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (a, b, *, alternative = "two-sided", confidence = 0.95))]
pub fn ttest_rel<'py>(
    py: Python<'py>,
    a: Vec<f64>,
    b: Vec<f64>,
    alternative: &str,
    confidence: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let settings = ttest::TTest { alternative: self::alternative(alternative)?, confidence };
    result_dict(py, &ttest::paired(&a, &b, settings).map_err(error)?)
}

/// One-way ANOVA of two or more groups, as SciPy's `f_oneway`.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
pub fn anova(py: Python<'_>, groups: Vec<Vec<f64>>) -> PyResult<Bound<'_, PyDict>> {
    let groups: Vec<Vec<f64>> = groups.into_iter().map(finite).collect();
    let slices: Vec<&[f64]> = groups.iter().map(Vec::as_slice).collect();
    result_dict(py, &anova_ops::one_way(&slices).map_err(error)?)
}

/// Mann–Whitney U (asymptotic, tie and continuity corrected), as SciPy's `mannwhitneyu`.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (a, b, *, alternative = "two-sided"))]
pub fn mannwhitneyu<'py>(py: Python<'py>, a: Vec<f64>, b: Vec<f64>, alternative: &str) -> PyResult<Bound<'py, PyDict>> {
    result_dict(
        py,
        &nonparametric::mann_whitney(&finite(a), &finite(b), self::alternative(alternative)?).map_err(error)?,
    )
}

/// Wilcoxon's signed-rank test of the pairs (`a`, `b`), as SciPy's `wilcoxon` (approx).
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (a, b, *, alternative = "two-sided"))]
pub fn wilcoxon<'py>(py: Python<'py>, a: Vec<f64>, b: Vec<f64>, alternative: &str) -> PyResult<Bound<'py, PyDict>> {
    result_dict(py, &nonparametric::wilcoxon(&a, &b, self::alternative(alternative)?).map_err(error)?)
}

/// Kruskal–Wallis H of two or more groups, as SciPy's `kruskal`.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
pub fn kruskal(py: Python<'_>, groups: Vec<Vec<f64>>) -> PyResult<Bound<'_, PyDict>> {
    let groups: Vec<Vec<f64>> = groups.into_iter().map(finite).collect();
    let slices: Vec<&[f64]> = groups.iter().map(Vec::as_slice).collect();
    result_dict(py, &nonparametric::kruskal_wallis(&slices).map_err(error)?)
}

/// Pearson's (default) or Spearman's correlation of the pairs (`x`, `y`).
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (x, y, *, method = "pearson", alternative = "two-sided"))]
pub fn correlation<'py>(
    py: Python<'py>,
    x: Vec<f64>,
    y: Vec<f64>,
    method: &str,
    alternative: &str,
) -> PyResult<Bound<'py, PyDict>> {
    let alternative = self::alternative(alternative)?;
    let result = match method {
        "pearson" => pearson(&x, &y, alternative, 0.95),
        "spearman" => spearman(&x, &y, alternative),
        other => return Err(PyValueError::new_err(format!("method {other:?}: pearson or spearman"))),
    };
    result_dict(py, &result.map_err(error)?)
}

/// The least-squares line through (`x`, `y`), as SciPy's `linregress`.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
pub fn linregress<'py>(py: Python<'py>, x: Vec<f64>, y: Vec<f64>) -> PyResult<Bound<'py, PyDict>> {
    let l = linear_regression(&x, &y).map_err(error)?;
    let d = PyDict::new(py);
    for (key, value) in [
        ("slope", l.slope),
        ("intercept", l.intercept),
        ("r", l.r),
        ("r_squared", l.r_squared),
        ("p_value", l.p_value),
        ("slope_se", l.slope_se),
        ("intercept_se", l.intercept_se),
    ] {
        d.set_item(key, value)?;
    }
    d.set_item("n", l.n)?;
    Ok(d)
}

/// `p_values` adjusted: `holm` (default), `bonferroni`, `sidak`, `fdr_bh` (statsmodels' names).
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (p_values, *, method = "holm"))]
pub fn multipletests(p_values: Vec<f64>, method: &str) -> PyResult<Vec<f64>> {
    let correction = match method {
        "holm" => Correction::Holm,
        "bonferroni" => Correction::Bonferroni,
        "sidak" => Correction::Sidak,
        "fdr_bh" => Correction::BenjaminiHochberg,
        "none" => Correction::None,
        other => {
            return Err(PyValueError::new_err(format!("method {other:?}: holm, bonferroni, sidak, fdr_bh or none")));
        }
    };
    Ok(adjust(&p_values, correction).map_err(error)?)
}

/// Shapiro–Wilk test of normality (3 <= n <= 5000).
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
pub fn shapiro<'py>(py: Python<'py>, values: Vec<f64>) -> PyResult<Bound<'py, PyDict>> {
    result_dict(py, &shapiro_wilk(&finite(values)).map_err(error)?)
}

/// One-sample Kolmogorov–Smirnov test against a normal distribution.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (values, *, mu = None, sigma = None))]
pub fn ks_1samp_normal<'py>(
    py: Python<'py>,
    values: Vec<f64>,
    mu: Option<f64>,
    sigma: Option<f64>,
) -> PyResult<Bound<'py, PyDict>> {
    result_dict(py, &ks1_ops(&finite(values), mu, sigma).map_err(error)?)
}

/// Two-sample Kolmogorov–Smirnov test.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
pub fn ks_2samp<'py>(py: Python<'py>, a: Vec<f64>, b: Vec<f64>) -> PyResult<Bound<'py, PyDict>> {
    result_dict(py, &ks2_ops(&finite(a), &finite(b)).map_err(error)?)
}

/// Exact small-sample Mann–Whitney U test.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (a, b, *, alternative = "two-sided"))]
pub fn mannwhitneyu_exact<'py>(
    py: Python<'py>,
    a: Vec<f64>,
    b: Vec<f64>,
    alternative: &str,
) -> PyResult<Bound<'py, PyDict>> {
    result_dict(
        py,
        &nonparametric::mann_whitney_exact(&finite(a), &finite(b), self::alternative(alternative)?).map_err(error)?,
    )
}

/// Exact small-sample Wilcoxon signed-rank test.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (a, b, *, alternative = "two-sided"))]
pub fn wilcoxon_exact<'py>(
    py: Python<'py>,
    a: Vec<f64>,
    b: Vec<f64>,
    alternative: &str,
) -> PyResult<Bound<'py, PyDict>> {
    result_dict(py, &nonparametric::wilcoxon_exact(&a, &b, self::alternative(alternative)?).map_err(error)?)
}

/// Tukey's HSD post-hoc comparisons over named groups `[(name, values), ...]`.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
pub fn tukey_hsd<'py>(py: Python<'py>, groups: Vec<(String, Vec<f64>)>) -> PyResult<Vec<(String, Bound<'py, PyDict>)>> {
    let cleaned: Vec<(String, Vec<f64>)> = groups.into_iter().map(|(n, v)| (n, finite(v))).collect();
    let refs: Vec<(&str, &[f64])> = cleaned.iter().map(|(n, v)| (n.as_str(), v.as_slice())).collect();
    let res = tukey_ops(&refs).map_err(error)?;
    res.into_iter().map(|(k, r)| Ok((k, result_dict(py, &r)?))).collect()
}

/// Dunn's post-hoc pairwise rank-sum comparisons over named groups.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (groups, *, method = "holm"))]
pub fn dunn<'py>(
    py: Python<'py>,
    groups: Vec<(String, Vec<f64>)>,
    method: &str,
) -> PyResult<Vec<(String, Bound<'py, PyDict>)>> {
    let correction = match method {
        "holm" => Correction::Holm,
        "bonferroni" => Correction::Bonferroni,
        "sidak" => Correction::Sidak,
        "fdr_bh" => Correction::BenjaminiHochberg,
        "none" => Correction::None,
        other => return Err(PyValueError::new_err(format!("method {other:?}: holm, bonferroni, sidak, fdr_bh or none"))),
    };
    let cleaned: Vec<(String, Vec<f64>)> = groups.into_iter().map(|(n, v)| (n, finite(v))).collect();
    let refs: Vec<(&str, &[f64])> = cleaned.iter().map(|(n, v)| (n.as_str(), v.as_slice())).collect();
    let res = dunn_ops(&refs, correction).map_err(error)?;
    res.into_iter().map(|(k, r)| Ok((k, result_dict(py, &r)?))).collect()
}

/// Polynomial least-squares fit of degree `degree`.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (x, y, *, degree = 2))]
pub fn poly_fit<'py>(py: Python<'py>, x: Vec<f64>, y: Vec<f64>, degree: usize) -> PyResult<Bound<'py, PyDict>> {
    let fit = poly_fit_ops(&x, &y, degree).map_err(error)?;
    let d = PyDict::new(py);
    d.set_item("params", fit.params)?;
    d.set_item("param_se", fit.param_se)?;
    d.set_item("r_squared", fit.r_squared)?;
    d.set_item("rmse", fit.rmse)?;
    d.set_item("residuals", fit.residuals)?;
    Ok(d)
}

/// Kaplan–Meier survival curve estimator.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (times, events, *, confidence = 0.95))]
pub fn kaplan_meier<'py>(
    py: Python<'py>,
    times: Vec<f64>,
    events: Vec<bool>,
    confidence: f64,
) -> PyResult<Bound<'py, PyDict>> {
    let km = km_ops(&times, &events, confidence).map_err(error)?;
    let d = PyDict::new(py);
    d.set_item("time", km.points.iter().map(|p| p.time).collect::<Vec<_>>())?;
    d.set_item("survival", km.points.iter().map(|p| p.survival).collect::<Vec<_>>())?;
    d.set_item("se", km.points.iter().map(|p| p.se).collect::<Vec<_>>())?;
    d.set_item("ci_low", km.points.iter().map(|p| p.ci_low).collect::<Vec<_>>())?;
    d.set_item("ci_high", km.points.iter().map(|p| p.ci_high).collect::<Vec<_>>())?;
    d.set_item("median_survival", km.median_survival)?;
    d.set_item("n", km.n)?;
    d.set_item("total_events", km.total_events)?;
    Ok(d)
}

/// Mantel–Haenszel log-rank test comparing two survival groups.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
pub fn log_rank<'py>(
    py: Python<'py>,
    times_a: Vec<f64>,
    events_a: Vec<bool>,
    times_b: Vec<f64>,
    events_b: Vec<bool>,
) -> PyResult<Bound<'py, PyDict>> {
    result_dict(py, &log_rank_ops(&times_a, &events_a, &times_b, &events_b).map_err(error)?)
}

struct PyDeviceTask<F>(F);
impl<T, F: FnOnce(garnish::core::compute::cubecl::prelude::Client) -> T> ComputeTask for PyDeviceTask<F> {
    type Output = T;
    fn run(self, client: garnish::core::compute::cubecl::prelude::Client) -> T {
        (self.0)(client)
    }
}

/// GPU/CPU PCA over a 2-D matrix `rows` (`[n_samples, n_features]`).
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (rows, *, components = 2))]
pub fn pca(rows: Vec<Vec<f64>>, components: usize) -> PyResult<Vec<Vec<f64>>> {
    let n_rows = rows.len();
    let n_cols = rows.first().map_or(0, Vec::len);
    if n_rows == 0 || n_cols == 0 {
        return Err(PyValueError::new_err("pca: input matrix must be non-empty"));
    }
    let k = components.max(1).min(n_cols);
    let mut feat_major = vec![0.0_f32; n_cols * n_rows];
    for (r, row) in rows.iter().enumerate() {
        if row.len() != n_cols {
            return Err(PyValueError::new_err("pca: ragged input rows"));
        }
        for (c, &v) in row.iter().enumerate() {
            feat_major[c * n_rows + r] = v as f32;
        }
    }
    let target = ComputeTarget::from_env().map_err(error)?;
    let projected = target
        .run(PyDeviceTask(move |client| {
            let model = PcaModel::fit::<f32>(&client, &feat_major, n_cols, n_rows, k);
            model.transform(&client, &feat_major, n_rows)
        }))
        .map_err(error)?;
    let mut out = vec![vec![0.0_f64; k]; n_rows];
    for comp in 0..k {
        for r in 0..n_rows {
            out[r][comp] = projected[comp * n_rows + r] as f64;
        }
    }
    Ok(out)
}

/// GPU/CPU K-Means clustering over `rows` (`[n_samples, n_features]`), returning integer labels.
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (rows, *, k = 3, seed = 0))]
pub fn kmeans(rows: Vec<Vec<f64>>, k: usize, seed: u64) -> PyResult<Vec<usize>> {
    let n_rows = rows.len();
    let n_cols = rows.first().map_or(0, Vec::len);
    if n_rows == 0 || n_cols == 0 {
        return Err(PyValueError::new_err("kmeans: input matrix must be non-empty"));
    }
    let mut data = Vec::with_capacity(n_rows * n_cols);
    for row in &rows {
        if row.len() != n_cols {
            return Err(PyValueError::new_err("kmeans: ragged input rows"));
        }
        data.extend(row.iter().map(|&v| v as f32));
    }
    let target = ComputeTarget::from_env().map_err(error)?;
    let res = target
        .run(PyDeviceTask(move |client| {
            cluster_kmeans(&client, &data, n_rows, n_cols, k, &KMeansOptions { seed, ..Default::default() })
        }))
        .map_err(error)?;
    Ok(res.labels)
}

/// GPU/CPU HDBSCAN clustering over `rows` (`[n_samples, n_features]`), returning labels (`-1` = noise).
#[gen_stub_pyfunction(module = "garnish._native.ops")]
#[pyfunction]
#[pyo3(signature = (rows, *, min_cluster_size = 5))]
pub fn hdbscan(rows: Vec<Vec<f64>>, min_cluster_size: usize) -> PyResult<Vec<i32>> {
    let n_rows = rows.len();
    let n_cols = rows.first().map_or(0, Vec::len);
    if n_rows == 0 || n_cols == 0 {
        return Err(PyValueError::new_err("hdbscan: input matrix must be non-empty"));
    }
    let mut data = Vec::with_capacity(n_rows * n_cols);
    for row in &rows {
        if row.len() != n_cols {
            return Err(PyValueError::new_err("hdbscan: ragged input rows"));
        }
        data.extend(row.iter().map(|&v| v as f32));
    }
    let target = ComputeTarget::from_env().map_err(error)?;
    let labels = target
        .run(PyDeviceTask(move |client| {
            cluster_hdbscan(
                &client,
                &data,
                n_rows,
                n_cols,
                &HdbscanOptions { min_cluster_size, ..Default::default() },
            )
        }))
        .map_err(error)?;
    Ok(labels)
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(describe, m)?)?;
    m.add_function(wrap_pyfunction!(ttest_ind, m)?)?;
    m.add_function(wrap_pyfunction!(ttest_rel, m)?)?;
    m.add_function(wrap_pyfunction!(anova, m)?)?;
    m.add_function(wrap_pyfunction!(mannwhitneyu, m)?)?;
    m.add_function(wrap_pyfunction!(mannwhitneyu_exact, m)?)?;
    m.add_function(wrap_pyfunction!(wilcoxon, m)?)?;
    m.add_function(wrap_pyfunction!(wilcoxon_exact, m)?)?;
    m.add_function(wrap_pyfunction!(kruskal, m)?)?;
    m.add_function(wrap_pyfunction!(correlation, m)?)?;
    m.add_function(wrap_pyfunction!(linregress, m)?)?;
    m.add_function(wrap_pyfunction!(multipletests, m)?)?;
    m.add_function(wrap_pyfunction!(shapiro, m)?)?;
    m.add_function(wrap_pyfunction!(ks_1samp_normal, m)?)?;
    m.add_function(wrap_pyfunction!(ks_2samp, m)?)?;
    m.add_function(wrap_pyfunction!(tukey_hsd, m)?)?;
    m.add_function(wrap_pyfunction!(dunn, m)?)?;
    m.add_function(wrap_pyfunction!(poly_fit, m)?)?;
    m.add_function(wrap_pyfunction!(kaplan_meier, m)?)?;
    m.add_function(wrap_pyfunction!(log_rank, m)?)?;
    m.add_function(wrap_pyfunction!(pca, m)?)?;
    m.add_function(wrap_pyfunction!(kmeans, m)?)?;
    m.add_function(wrap_pyfunction!(hdbscan, m)?)?;
    Ok(())
}
