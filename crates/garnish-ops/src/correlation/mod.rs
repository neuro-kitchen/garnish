//! Correlation and simple linear regression. Pearson's r (p from Student's t with n − 2 degrees
//! of freedom, the interval by Fisher's z), Spearman's ρ (Pearson's r of the ranks, the same t
//! approximation, as SciPy's `spearmanr`), and the least-squares line (SciPy's `linregress`).

use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, Normal};

use crate::describe::mean;
use crate::dist::{Alternative, t_p};
use crate::rank::rank_average;
use crate::result::TestResult;
use crate::{OpsError, OpsResult};

fn pairs(op: &'static str, x: &[f64], y: &[f64], need: usize) -> OpsResult<()> {
    if x.len() != y.len() {
        return Err(OpsError::Parameter { op, message: format!("{} x values and {} y values", x.len(), y.len()) });
    }
    if x.len() < need {
        return Err(OpsError::TooFew { op, need, got: x.len() });
    }
    Ok(())
}

/// Σ(x − x̄)², Σ(y − ȳ)², Σ(x − x̄)(y − ȳ).
fn sums(x: &[f64], y: &[f64]) -> (f64, f64, f64) {
    let (mx, my) = (mean(x), mean(y));
    x.iter().zip(y).fold((0.0, 0.0, 0.0), |(sxx, syy, sxy), (a, b)| {
        let (dx, dy) = (a - mx, b - my);
        (sxx + dx * dx, syy + dy * dy, sxy + dx * dy)
    })
}

fn r_of(x: &[f64], y: &[f64]) -> f64 {
    let (sxx, syy, sxy) = sums(x, y);
    (sxy / (sxx * syy).sqrt()).clamp(-1.0, 1.0)
}

/// The p-value of a correlation `r` of `n` pairs (Student's t with n − 2 degrees of freedom).
fn r_test(name: &str, symbol: &str, r: f64, n: usize, alternative: Alternative) -> TestResult {
    let df = n as f64 - 2.0;
    let t = r * (df / (1.0 - r * r)).sqrt();
    let p = if r.abs() == 1.0 {
        match alternative {
            Alternative::TwoSided => 0.0,
            Alternative::Greater => {
                if r > 0.0 {
                    0.0
                } else {
                    1.0
                }
            }
            Alternative::Less => {
                if r < 0.0 {
                    0.0
                } else {
                    1.0
                }
            }
        }
    } else {
        t_p(t, df, alternative)
    };
    let mut result = TestResult::new(name, symbol, r, p);
    result.df = Some(df);
    result.alternative = alternative;
    result.estimate = Some(r);
    result.n = vec![n];
    result
}

/// Pearson's correlation of `x` and `y`, with the two-sided confidence interval of r at
/// `confidence` by Fisher's z transform.
pub fn pearson(x: &[f64], y: &[f64], alternative: Alternative, confidence: f64) -> OpsResult<TestResult> {
    pairs("Pearson correlation", x, y, 3)?;
    let r = r_of(x, y);
    let mut result = r_test("Pearson correlation", "r", r, x.len(), alternative);
    if x.len() > 3 {
        let z = r.atanh();
        let se = 1.0 / (x.len() as f64 - 3.0).sqrt();
        let crit = Normal::new(0.0, 1.0).expect("the standard normal").inverse_cdf(0.5 + confidence / 2.0);
        result.ci = Some(((z - crit * se).tanh(), (z + crit * se).tanh()));
    }
    Ok(result)
}

/// Spearman's rank correlation of `x` and `y`: Pearson's r of their ranks (ties averaged).
pub fn spearman(x: &[f64], y: &[f64], alternative: Alternative) -> OpsResult<TestResult> {
    pairs("Spearman correlation", x, y, 3)?;
    let (rx, _) = rank_average(x);
    let (ry, _) = rank_average(y);
    Ok(r_test("Spearman correlation", "ρ", r_of(&rx, &ry), x.len(), alternative))
}

/// The least-squares line y = intercept + slope · x.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Regression {
    pub slope: f64,
    pub intercept: f64,
    /// Pearson's r.
    pub r: f64,
    pub r_squared: f64,
    /// Whether the slope differs from 0 (two-sided, Student's t with n − 2 degrees of freedom).
    pub p_value: f64,
    pub slope_se: f64,
    pub intercept_se: f64,
    pub n: usize,
}

impl Regression {
    /// y at `x` on the line.
    pub fn predict(&self, x: f64) -> f64 {
        self.intercept + self.slope * x
    }
}

/// The least-squares line through (`x`, `y`) (SciPy's `linregress`).
pub fn linear_regression(x: &[f64], y: &[f64]) -> OpsResult<Regression> {
    pairs("linear regression", x, y, 3)?;
    let n = x.len() as f64;
    let (sxx, syy, sxy) = sums(x, y);
    if sxx == 0.0 {
        return Err(OpsError::Parameter { op: "linear regression", message: "every x is the same: no slope".into() });
    }
    let slope = sxy / sxx;
    let intercept = mean(y) - slope * mean(x);
    let r = if syy == 0.0 { 0.0 } else { (sxy / (sxx * syy).sqrt()).clamp(-1.0, 1.0) };
    let df = n - 2.0;
    let slope_se = ((1.0 - r * r) * syy / sxx / df).sqrt();
    let sum_x2: f64 = x.iter().map(|v| v * v).sum();
    let p_value = if slope_se == 0.0 { 0.0 } else { t_p(slope / slope_se, df, Alternative::TwoSided) };
    Ok(Regression {
        slope,
        intercept,
        r,
        r_squared: r * r,
        p_value,
        slope_se,
        intercept_se: slope_se * (sum_x2 / n).sqrt(),
        n: x.len(),
    })
}
