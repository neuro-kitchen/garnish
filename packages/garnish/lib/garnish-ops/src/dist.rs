//! The distributions tests are judged by (statrs): Student's t, Fisher's F, χ² and the normal.
//! Upper tails use the survival function directly, so small p-values keep their digits instead of
//! rounding to 1 − 1.
//!
//! Callers check the degrees of freedom; a distribution that cannot be made is a bug here.

use serde::{Deserialize, Serialize};
use statrs::distribution::{ChiSquared, ContinuousCDF, FisherSnedecor, Normal, StudentsT};

/// Which way a test looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Alternative {
    /// Different in either direction.
    #[default]
    TwoSided,
    /// The first is smaller (or the statistic is below its null value).
    Less,
    /// The first is larger.
    Greater,
}

impl Alternative {
    /// The p-value of `statistic` for a distribution symmetric about 0, given its lower and upper
    /// tail functions.
    fn p(self, statistic: f64, cdf: impl Fn(f64) -> f64, sf: impl Fn(f64) -> f64) -> f64 {
        match self {
            Self::TwoSided => (2.0 * sf(statistic.abs())).min(1.0),
            Self::Less => cdf(statistic),
            Self::Greater => sf(statistic),
        }
    }
}

fn students_t(df: f64) -> StudentsT {
    StudentsT::new(0.0, 1.0, df).expect("degrees of freedom > 0")
}

fn standard_normal() -> Normal {
    Normal::new(0.0, 1.0).expect("the standard normal")
}

/// The p-value of a t statistic with `df` degrees of freedom.
pub fn t_p(t: f64, df: f64, alternative: Alternative) -> f64 {
    let dist = students_t(df);
    alternative.p(t, |x| dist.cdf(x), |x| dist.sf(x))
}

/// The `p` quantile of Student's t with `df` degrees of freedom.
pub fn t_quantile(p: f64, df: f64) -> f64 {
    students_t(df).inverse_cdf(p)
}

/// The p-value of a standard-normal statistic.
pub fn z_p(z: f64, alternative: Alternative) -> f64 {
    let dist = standard_normal();
    alternative.p(z, |x| dist.cdf(x), |x| dist.sf(x))
}

/// The `p` quantile of the standard normal (Q–Q plots, z intervals).
pub fn z_quantile(p: f64) -> f64 {
    standard_normal().inverse_cdf(p)
}

/// The upper tail of Fisher's F with `d1` and `d2` degrees of freedom.
pub fn f_sf(f: f64, d1: f64, d2: f64) -> f64 {
    FisherSnedecor::new(d1, d2).expect("degrees of freedom > 0").sf(f)
}

/// The upper tail of χ² with `k` degrees of freedom.
pub fn chi2_sf(x: f64, k: f64) -> f64 {
    ChiSquared::new(k).expect("degrees of freedom > 0").sf(x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_values() {
        // t(10): the two-sided 5 % critical value is 2.228
        assert!((t_quantile(0.975, 10.0) - 2.228_138_851_986_274).abs() < 1e-9);
        assert!((t_p(2.228_138_851_986_274, 10.0, Alternative::TwoSided) - 0.05).abs() < 1e-9);
        assert!((z_p(1.959_963_984_540_054, Alternative::TwoSided) - 0.05).abs() < 1e-9);
        assert!((z_p(-1.644_853_626_951_472_2, Alternative::Less) - 0.05).abs() < 1e-9);
        assert!((chi2_sf(3.841_458_820_694_124, 1.0) - 0.05).abs() < 1e-9);
        assert!((f_sf(4.964_602_743_730_711, 1.0, 10.0) - 0.05).abs() < 1e-9);
    }
}
