//! `garnish.ops`: the statistics, from Python. Values are any sequence of numbers (lists, NumPy
//! arrays); non-finite values are left out. Results are dictionaries: the same fields as Rust's
//! `TestResult` (statistic, df, p_value, estimate, ci, effect, n). Every parameter's default is in
//! the signature (the stub shows it).

use garnish::ops::corrections::{Correction, adjust};
use garnish::ops::correlation::{linear_regression, pearson, spearman};
use garnish::ops::describe::{Describe, summarize};
use garnish::ops::dist::Alternative;
use garnish::ops::result::TestResult;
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
    Ok(adjust(&p_values, correction))
}

pub fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(describe, m)?)?;
    m.add_function(wrap_pyfunction!(ttest_ind, m)?)?;
    m.add_function(wrap_pyfunction!(ttest_rel, m)?)?;
    m.add_function(wrap_pyfunction!(anova, m)?)?;
    m.add_function(wrap_pyfunction!(mannwhitneyu, m)?)?;
    m.add_function(wrap_pyfunction!(wilcoxon, m)?)?;
    m.add_function(wrap_pyfunction!(kruskal, m)?)?;
    m.add_function(wrap_pyfunction!(correlation, m)?)?;
    m.add_function(wrap_pyfunction!(linregress, m)?)?;
    m.add_function(wrap_pyfunction!(multipletests, m)?)?;
    Ok(())
}
