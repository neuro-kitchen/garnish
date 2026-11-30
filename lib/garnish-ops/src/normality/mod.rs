//! Normality and goodness-of-fit tests:
//! - **Shapiro–Wilk** (`shapiro_wilk`): Royston (1992/1995) approximation for $3 \le n \le 5000$.
//! - **Kolmogorov–Smirnov** (`ks_1samp_normal`, `ks_2samp`): one-sample against a normal
//!   distribution and two-sample empirical CDF comparison.

use statrs::distribution::{ContinuousCDF, Normal};

use crate::describe::mean;
use crate::result::TestResult;
use crate::{OpsError, OpsResult};

fn sample_sd(values: &[f64]) -> f64 {
    let m = mean(values);
    let ss: f64 = values.iter().map(|v| (v - m).powi(2)).sum();
    (ss / (values.len() - 1) as f64).sqrt()
}

fn poly(c: &[f64], x: f64) -> f64 {
    c.iter().rev().fold(0.0, |acc, &coef| acc * x + coef)
}

/// Shapiro–Wilk test of normality (Royston 1995, Algorithm AS R94), valid for $3 \le n \le 5000$.
pub fn shapiro_wilk(values: &[f64]) -> OpsResult<TestResult> {
    let n = values.len();
    if n < 3 {
        return Err(OpsError::TooFew { op: "Shapiro–Wilk", need: 3, got: n });
    }
    if n > 5000 {
        return Err(OpsError::Parameter {
            op: "Shapiro–Wilk",
            message: format!("supports up to 5000 values, got {n}"),
        });
    }
    let mut x = values.to_vec();
    x.sort_by(f64::total_cmp);
    let range = x[n - 1] - x[0];
    if range == 0.0 {
        let mut res = TestResult::new("Shapiro–Wilk", "W", 1.0, 1.0);
        res.n = vec![n];
        return Ok(res);
    }

    let norm = Normal::new(0.0, 1.0).expect("standard normal");
    let nf = n as f64;
    let m: Vec<f64> = (1..=n).map(|i| norm.inverse_cdf((i as f64 - 0.375) / (nf + 0.25))).collect();
    let m_sq: f64 = m.iter().map(|v| v * v).sum();

    let mut a = vec![0.0; n];
    let u = 1.0 / nf.sqrt();

    if n == 3 {
        let s = std::f64::consts::FRAC_1_SQRT_2;
        a[0] = -s;
        a[2] = s;
    } else {
        let c1 = [0.0, 0.221_157, -0.147_981, -2.071_19, 4.434_685, -2.706_056];
        let c2 = [0.0, 0.042_981, -0.293_762, -1.752_461, 5.682_633, -3.582_633];
        a[n - 1] = m[n - 1] / m_sq.sqrt() + poly(&c1, u);
        a[0] = -a[n - 1];
        if n <= 5 {
            let phi = (m_sq - 2.0 * m[n - 1] * m[n - 1]) / (1.0 - 2.0 * a[n - 1] * a[n - 1]);
            let phi_sqrt = phi.sqrt();
            for i in 1..(n - 1) {
                a[i] = m[i] / phi_sqrt;
            }
        } else {
            a[n - 2] = m[n - 2] / m_sq.sqrt() + poly(&c2, u);
            a[1] = -a[n - 2];
            let phi = (m_sq - 2.0 * m[n - 1] * m[n - 1] - 2.0 * m[n - 2] * m[n - 2])
                / (1.0 - 2.0 * a[n - 1] * a[n - 1] - 2.0 * a[n - 2] * a[n - 2]);
            let phi_sqrt = phi.sqrt();
            for i in 2..(n - 2) {
                a[i] = m[i] / phi_sqrt;
            }
        }
    }

    let mean_x = mean(&x);
    let ss: f64 = x.iter().map(|v| (v - mean_x).powi(2)).sum();
    let num: f64 = a.iter().zip(&x).map(|(ai, xi)| ai * xi).sum();
    let w = ((num * num) / ss).clamp(0.0, 1.0);

    let p = if n == 3 {
        let q = (6.0 / std::f64::consts::PI) * ((w.sqrt()).asin() - (0.75_f64.sqrt()).asin());
        (1.0 - q).clamp(0.0, 1.0)
    } else if n <= 11 {
        let gamma = 0.459 * nf - 2.273;
        let y = (1.0 - w).max(1e-15).ln();
        let mu = -0.000_671_4 * nf.powi(3) + 0.025_054 * nf.powi(2) - 0.399_78 * nf + 0.544_0;
        let sigma = (-0.002_032_2 * nf.powi(3) + 0.062_767 * nf.powi(2) - 0.778_57 * nf + 1.382_2).exp();
        let z = (-(gamma - y).max(1e-15).ln() - mu) / sigma;
        norm.sf(z).clamp(0.0, 1.0)
    } else {
        let ln_n = nf.ln();
        let y = (1.0 - w).max(1e-15).ln();
        let mu = 0.003_891_5 * ln_n.powi(3) - 0.083_751 * ln_n.powi(2) - 0.310_82 * ln_n - 1.586_1;
        let sigma = (0.003_030_2 * ln_n.powi(2) - 0.082_676 * ln_n - 0.480_3).exp();
        let z = (y - mu) / sigma;
        norm.sf(z).clamp(0.0, 1.0)
    };

    let mut res = TestResult::new("Shapiro–Wilk", "W", w, p);
    res.n = vec![n];
    Ok(res)
}

/// Kolmogorov survival function $P(K > \lambda) = 2 \sum_{k=1}^{\infty} (-1)^{k-1} e^{-2 k^2 \lambda^2}$.
fn kolmogorov_sf(lambda: f64) -> f64 {
    if lambda <= 0.0 {
        return 1.0;
    }
    let mut sum = 0.0;
    for k in 1..=100 {
        let kf = k as f64;
        let term = (-2.0 * kf * kf * lambda * lambda).exp();
        if k % 2 == 1 {
            sum += term;
        } else {
            sum -= term;
        }
        if term < 1e-15 {
            break;
        }
    }
    (2.0 * sum).clamp(0.0, 1.0)
}

/// One-sample Kolmogorov–Smirnov test against $\mathcal{N}(\mu, \sigma^2)$. If `mu` or `sigma`
/// is `None`, it is estimated from `values`.
pub fn ks_1samp_normal(values: &[f64], mu: Option<f64>, sigma: Option<f64>) -> OpsResult<TestResult> {
    if values.len() < 2 {
        return Err(OpsError::TooFew { op: "Kolmogorov–Smirnov 1-sample", need: 2, got: values.len() });
    }
    let m = mu.unwrap_or_else(|| mean(values));
    let s = sigma.unwrap_or_else(|| sample_sd(values));
    if s <= 0.0 || !s.is_finite() {
        return Err(OpsError::Parameter {
            op: "Kolmogorov–Smirnov 1-sample",
            message: format!("sigma must be positive and finite, got {s}"),
        });
    }
    let norm = Normal::new(m, s).expect("valid normal");
    let mut x = values.to_vec();
    x.sort_by(f64::total_cmp);
    let n = x.len() as f64;
    let mut d = 0.0_f64;
    for (i, &v) in x.iter().enumerate() {
        let f = norm.cdf(v);
        let d_plus = (i as f64 + 1.0) / n - f;
        let d_minus = f - (i as f64) / n;
        d = d.max(d_plus).max(d_minus);
    }
    let en = n.sqrt();
    let lambda = (en + 0.12 + 0.11 / en) * d;
    let p = kolmogorov_sf(lambda);
    let mut res = TestResult::new("Kolmogorov–Smirnov (1-sample normal)", "D", d, p);
    res.n = vec![values.len()];
    Ok(res)
}

/// Two-sample Kolmogorov–Smirnov test comparing empirical CDFs of `a` and `b`.
pub fn ks_2samp(a: &[f64], b: &[f64]) -> OpsResult<TestResult> {
    if a.is_empty() || b.is_empty() {
        return Err(OpsError::TooFew { op: "Kolmogorov–Smirnov 2-sample", need: 1, got: a.len().min(b.len()) });
    }
    let mut xa = a.to_vec();
    let mut xb = b.to_vec();
    xa.sort_by(f64::total_cmp);
    xb.sort_by(f64::total_cmp);
    let (na, nb) = (xa.len() as f64, xb.len() as f64);
    let (mut i, mut j) = (0usize, 0usize);
    let mut d = 0.0_f64;
    while i < xa.len() && j < xb.len() {
        let v = xa[i].min(xb[j]);
        while i < xa.len() && xa[i] <= v {
            i += 1;
        }
        while j < xb.len() && xb[j] <= v {
            j += 1;
        }
        let diff = (i as f64 / na - j as f64 / nb).abs();
        d = d.max(diff);
    }
    let en = (na * nb / (na + nb)).sqrt();
    let lambda = (en + 0.12 + 0.11 / en) * d;
    let p = kolmogorov_sf(lambda);
    let mut res = TestResult::new("Kolmogorov–Smirnov (2-sample)", "D", d, p);
    res.n = vec![a.len(), b.len()];
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapiro_and_ks_distinguish_normal_from_skewed() {
        let normal_like = [-1.6, -1.1, -0.7, -0.4, -0.1, 0.0, 0.2, 0.5, 0.8, 1.2, 1.7];
        let sw = shapiro_wilk(&normal_like).unwrap();
        assert!(sw.statistic > 0.95);
        assert!(sw.p_value > 0.5);

        let skewed = [0.0, 0.01, 0.02, 0.03, 0.04, 0.05, 0.1, 0.2, 10.0, 25.0];
        let sw_bad = shapiro_wilk(&skewed).unwrap();
        assert!(sw_bad.p_value < 0.01);

        let ks2 = ks_2samp(&normal_like, &[10.0, 11.0, 12.0, 13.0, 14.0]).unwrap();
        assert!((ks2.statistic - 1.0).abs() < 1e-12);
        assert!(ks2.p_value < 0.01);
    }
}
