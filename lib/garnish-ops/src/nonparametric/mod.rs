//! Rank tests, for data a mean does not describe well: Mann–Whitney U (two groups), Wilcoxon's
//! signed-rank test (pairs), Kruskal–Wallis H (several groups).
//!
//! All use the normal (or χ²) approximation with the tie correction, as SciPy's `method =
//! "asymptotic"` / `"approx"`: Mann–Whitney with the continuity correction, Wilcoxon without
//! (`correction=False`), zero differences dropped (`zero_method="wilcox"`). Exact distributions for
//! small samples come later; the approximation is good from about ten values per group.

use crate::dist::{Alternative, chi2_sf, z_p};
use crate::rank::{rank_average, tie_sum};
use crate::result::TestResult;
use crate::{OpsError, OpsResult};
use statrs::distribution::{ContinuousCDF, Normal};

fn normal_sf(z: f64) -> f64 {
    Normal::new(0.0, 1.0).expect("the standard normal").sf(z)
}

/// Mann–Whitney U: whether values of `a` tend to be larger or smaller than those of `b`. The
/// statistic is U of `a` (SciPy's); effect: the rank-biserial correlation 2U / (n₁n₂) − 1 (positive
/// when `a` tends larger).
pub fn mann_whitney(a: &[f64], b: &[f64], alternative: Alternative) -> OpsResult<TestResult> {
    if a.is_empty() || b.is_empty() {
        return Err(OpsError::TooFew { op: "Mann–Whitney U", need: 1, got: a.len().min(b.len()) });
    }
    let (n1, n2) = (a.len() as f64, b.len() as f64);
    let all: Vec<f64> = a.iter().chain(b).copied().collect();
    let (ranks, ties) = rank_average(&all);
    let r1: f64 = ranks[..a.len()].iter().sum();
    let u1 = r1 - n1 * (n1 + 1.0) / 2.0;
    let u2 = n1 * n2 - u1;
    let n = n1 + n2;
    let mu = n1 * n2 / 2.0;
    let s = (n1 * n2 / 12.0 * ((n + 1.0) - tie_sum(&ties) / (n * (n - 1.0)))).sqrt();
    // With the continuity correction, as SciPy: the larger U for two sides, else the one the
    // alternative points to
    let p = match alternative {
        Alternative::TwoSided => (2.0 * normal_sf((u1.max(u2) - mu - 0.5) / s)).min(1.0),
        Alternative::Greater => normal_sf((u1 - mu - 0.5) / s),
        Alternative::Less => normal_sf((u2 - mu - 0.5) / s),
    };
    let mut result = TestResult::new("Mann–Whitney U", "U", u1, p);
    result.alternative = alternative;
    result.effect = Some(("rank-biserial r".into(), 2.0 * u1 / (n1 * n2) - 1.0));
    result.n = vec![a.len(), b.len()];
    Ok(result)
}

/// Wilcoxon's signed-rank test of pairs (`a`, `b`): whether the differences a − b centre on 0.
/// Zero differences are dropped. The statistic is the smaller rank sum for two sides, else the sum
/// of the positive differences' ranks (SciPy's); effect: the matched-pairs rank-biserial
/// correlation (R⁺ − R⁻) / (R⁺ + R⁻).
pub fn wilcoxon(a: &[f64], b: &[f64], alternative: Alternative) -> OpsResult<TestResult> {
    if a.len() != b.len() {
        return Err(OpsError::Parameter {
            op: "Wilcoxon signed-rank",
            message: format!("{} and {} values: pairs need equal counts", a.len(), b.len()),
        });
    }
    let differences: Vec<f64> = a.iter().zip(b).map(|(x, y)| x - y).filter(|d| *d != 0.0).collect();
    if differences.is_empty() {
        return Err(OpsError::TooFew { op: "Wilcoxon signed-rank (non-zero differences)", need: 1, got: 0 });
    }
    let n = differences.len() as f64;
    let magnitudes: Vec<f64> = differences.iter().map(|d| d.abs()).collect();
    let (ranks, ties) = rank_average(&magnitudes);
    let plus: f64 = ranks.iter().zip(&differences).filter(|(_, d)| **d > 0.0).map(|(r, _)| r).sum();
    let minus: f64 = ranks.iter().zip(&differences).filter(|(_, d)| **d < 0.0).map(|(r, _)| r).sum();
    let mean = n * (n + 1.0) / 4.0;
    let se = (n * (n + 1.0) * (2.0 * n + 1.0) / 24.0 - tie_sum(&ties) / 48.0).sqrt();
    let z = (plus - mean) / se;
    let statistic = if alternative == Alternative::TwoSided { plus.min(minus) } else { plus };
    let mut result = TestResult::new("Wilcoxon signed-rank", "W", statistic, z_p(z, alternative));
    result.alternative = alternative;
    result.effect = Some(("matched-pairs rank-biserial r".into(), (plus - minus) / (plus + minus)));
    result.n = vec![differences.len()];
    Ok(result)
}

/// Kruskal–Wallis H: whether several groups come from the same distribution (the rank analogue of
/// one-way ANOVA). Tie-corrected, judged by χ² with k − 1 degrees of freedom; effect: η²_H =
/// (H − k + 1) / (N − k).
pub fn kruskal_wallis(groups: &[&[f64]]) -> OpsResult<TestResult> {
    if groups.len() < 2 {
        return Err(OpsError::TooFew { op: "Kruskal–Wallis (groups)", need: 2, got: groups.len() });
    }
    if let Some(empty) = groups.iter().position(|g| g.is_empty()) {
        return Err(OpsError::Parameter { op: "Kruskal–Wallis", message: format!("group {empty} has no values") });
    }
    let all: Vec<f64> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let n = all.len() as f64;
    let k = groups.len() as f64;
    let (ranks, ties) = rank_average(&all);
    let mut start = 0;
    let mut sum = 0.0;
    for g in groups {
        let r: f64 = ranks[start..start + g.len()].iter().sum();
        sum += r * r / g.len() as f64;
        start += g.len();
    }
    let h = (12.0 / (n * (n + 1.0)) * sum - 3.0 * (n + 1.0)) / (1.0 - tie_sum(&ties) / (n * n * n - n));
    let mut result = TestResult::new("Kruskal–Wallis", "H", h, chi2_sf(h, k - 1.0));
    result.df = Some(k - 1.0);
    result.effect = Some(("η²_H".into(), (h - k + 1.0) / (n - k)));
    result.n = groups.iter().map(|g| g.len()).collect();
    Ok(result)
}
