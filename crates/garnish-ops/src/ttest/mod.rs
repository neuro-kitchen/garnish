//! Student's t-tests: one sample, two samples (Student's, equal variances; Welch's, not), paired.
//! Each reports the estimate (a mean, or a difference of means) with its confidence interval, and
//! Cohen's d. Checked against SciPy's `ttest_1samp`, `ttest_ind` and `ttest_rel`.

use crate::describe::{mean, variance};
use crate::dist::{Alternative, t_p, t_quantile};
use crate::result::TestResult;
use crate::{OpsError, OpsResult};

/// Settings of every t-test.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TTest {
    pub alternative: Alternative,
    /// Confidence level of the estimate's interval.
    pub confidence: f64,
}

impl Default for TTest {
    fn default() -> Self {
        Self { alternative: Alternative::TwoSided, confidence: 0.95 }
    }
}

/// The confidence interval of `estimate` with standard error `se` and `df` degrees of freedom:
/// two-sided, or one-sided (an infinite bound) as the alternative is.
fn interval(estimate: f64, se: f64, df: f64, settings: TTest) -> (f64, f64) {
    let alpha = 1.0 - settings.confidence;
    match settings.alternative {
        Alternative::TwoSided => {
            let half = t_quantile(1.0 - alpha / 2.0, df) * se;
            (estimate - half, estimate + half)
        }
        Alternative::Less => (f64::NEG_INFINITY, estimate + t_quantile(1.0 - alpha, df) * se),
        Alternative::Greater => (estimate - t_quantile(1.0 - alpha, df) * se, f64::INFINITY),
    }
}

fn need(op: &'static str, values: &[f64], n: usize) -> OpsResult<()> {
    if values.len() < n { Err(OpsError::TooFew { op, need: n, got: values.len() }) } else { Ok(()) }
}

/// Whether the mean of `x` differs from `mu`. Estimate: the mean of `x`; effect: Cohen's d,
/// (mean − mu) / sd.
pub fn one_sample(x: &[f64], mu: f64, settings: TTest) -> OpsResult<TestResult> {
    need("one-sample t-test", x, 2)?;
    let (n, m, sd) = (x.len() as f64, mean(x), variance(x).sqrt());
    let se = sd / n.sqrt();
    let df = n - 1.0;
    let t = (m - mu) / se;
    let mut result = TestResult::new("one-sample t-test", "t", t, t_p(t, df, settings.alternative));
    result.df = Some(df);
    result.alternative = settings.alternative;
    result.estimate = Some(m);
    let (lo, hi) = interval(m - mu, se, df, settings);
    result.ci = Some((lo + mu, hi + mu));
    result.effect = Some(("Cohen's d".into(), (m - mu) / sd));
    result.n = vec![x.len()];
    Ok(result)
}

/// Whether the means of `a` and `b` differ: Student's test (`equal_variances`, a pooled variance)
/// or Welch's (each its own variance, Welch–Satterthwaite degrees of freedom). Estimate: mean(a) −
/// mean(b); effect: Cohen's d, over the pooled SD (Student's) or the root mean of the two variances
/// (Welch's).
pub fn two_sample(a: &[f64], b: &[f64], equal_variances: bool, settings: TTest) -> OpsResult<TestResult> {
    let name = if equal_variances { "Student's t-test" } else { "Welch's t-test" };
    need(name, a, 2)?;
    need(name, b, 2)?;
    let (n1, n2) = (a.len() as f64, b.len() as f64);
    let (v1, v2) = (variance(a), variance(b));
    let difference = mean(a) - mean(b);
    let (se, df, sd) = if equal_variances {
        let pooled = ((n1 - 1.0) * v1 + (n2 - 1.0) * v2) / (n1 + n2 - 2.0);
        ((pooled * (1.0 / n1 + 1.0 / n2)).sqrt(), n1 + n2 - 2.0, pooled.sqrt())
    } else {
        let (e1, e2) = (v1 / n1, v2 / n2);
        let df = (e1 + e2).powi(2) / (e1 * e1 / (n1 - 1.0) + e2 * e2 / (n2 - 1.0));
        ((e1 + e2).sqrt(), df, ((v1 + v2) / 2.0).sqrt())
    };
    let t = difference / se;
    let mut result = TestResult::new(name, "t", t, t_p(t, df, settings.alternative));
    result.df = Some(df);
    result.alternative = settings.alternative;
    result.estimate = Some(difference);
    result.ci = Some(interval(difference, se, df, settings));
    result.effect = Some(("Cohen's d".into(), difference / sd));
    result.n = vec![a.len(), b.len()];
    Ok(result)
}

/// Whether paired measurements `a` and `b` (the same subjects, in the same order) differ: the
/// one-sample test of the differences a − b against 0. Estimate: the mean difference; effect:
/// Cohen's d_z, the mean difference over the differences' SD.
pub fn paired(a: &[f64], b: &[f64], settings: TTest) -> OpsResult<TestResult> {
    if a.len() != b.len() {
        return Err(OpsError::Parameter {
            op: "paired t-test",
            message: format!("{} and {} values: pairs need equal counts", a.len(), b.len()),
        });
    }
    let differences: Vec<f64> = a.iter().zip(b).map(|(x, y)| x - y).collect();
    let mut result = one_sample(&differences, 0.0, settings)?;
    result.test = "paired t-test".into();
    if let Some((_, d)) = &result.effect {
        result.effect = Some(("Cohen's d_z".into(), *d));
    }
    Ok(result)
}
