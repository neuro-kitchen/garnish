//! Post-hoc multiple comparisons after omnibus tests:
//! - **Tukey's HSD** (Tukey–Kramer for unequal group sizes) after one-way ANOVA, judged by the
//!   studentized range distribution $Q_{k,\nu}$.
//! - **Dunn's test** after Kruskal–Wallis, with tie correction and configurable p-value adjustment.

use garnish_core::Table;
use statrs::distribution::{Continuous, ContinuousCDF, Normal};
use statrs::function::gamma::ln_gamma;

use crate::corrections::{Correction, adjust};
use crate::describe::mean;
use crate::dist::{Alternative, z_p};
use crate::rank::{rank_average, tie_sum};
use crate::result::{TestResult, results_table};
use crate::{OpsError, OpsResult};

/// Upper tail $P(Q_{k, \nu} \ge q)$ of the studentized range distribution for $k$ groups and
/// $\nu$ error degrees of freedom, evaluated by Gauss–Legendre quadrature over the exact integral
/// representation.
pub fn studentized_range_sf(q: f64, k: usize, df: f64) -> f64 {
    if q <= 0.0 || k < 2 || df <= 0.0 {
        return 1.0;
    }
    let cdf = studentized_range_cdf(q, k as f64, df);
    (1.0 - cdf).clamp(0.0, 1.0)
}

/// 16-point Gauss–Legendre nodes and weights on `[-1, 1]`.
const GL16: [(f64, f64); 16] = [
    (-0.989_400_934_991_649_9, 0.027_152_459_411_754_1),
    (-0.944_575_023_073_232_6, 0.062_253_523_938_647_9),
    (-0.865_631_202_387_831_8, 0.095_158_511_682_492_8),
    (-0.755_404_408_355_003_0, 0.124_628_971_255_533_9),
    (-0.617_876_244_402_643_8, 0.149_595_988_816_576_7),
    (-0.458_016_777_657_227_4, 0.169_156_519_395_002_5),
    (-0.281_603_550_779_258_9, 0.182_603_415_044_923_6),
    (-0.095_012_509_837_637_4, 0.189_450_610_455_068_5),
    (0.095_012_509_837_637_4, 0.189_450_610_455_068_5),
    (0.281_603_550_779_258_9, 0.182_603_415_044_923_6),
    (0.458_016_777_657_227_4, 0.169_156_519_395_002_5),
    (0.617_876_244_402_643_8, 0.149_595_988_816_576_7),
    (0.755_404_408_355_003_0, 0.124_628_971_255_533_9),
    (0.865_631_202_387_831_8, 0.095_158_511_682_492_8),
    (0.944_575_023_073_232_6, 0.062_253_523_938_647_9),
    (0.989_400_934_991_649_9, 0.027_152_459_411_754_1),
];

/// Inner range CDF $P(\max Z_i - \min Z_i \le w) = k \int_{-\infty}^{\infty} \phi(z) [\Phi(z+w) - \Phi(z)]^{k-1} dz$.
fn normal_range_cdf(w: f64, k: f64, norm: &Normal) -> f64 {
    if w <= 0.0 {
        return 0.0;
    }
    // Integrate over z in [-8, 8] using 4 composite 16-point Gauss-Legendre panels
    let panels = [(-8.0, -3.0), (-3.0, 0.0), (0.0, 3.0), (3.0, 8.0)];
    let mut sum = 0.0;
    for (a, b) in panels {
        let mid = 0.5 * (a + b);
        let half = 0.5 * (b - a);
        for &(node, weight) in &GL16 {
            let z = mid + half * node;
            let diff = (norm.cdf(z + w) - norm.cdf(z)).max(0.0);
            sum += weight * half * norm.pdf(z) * diff.powf(k - 1.0);
        }
    }
    (k * sum).clamp(0.0, 1.0)
}

fn studentized_range_cdf(q: f64, k: f64, df: f64) -> f64 {
    let norm = Normal::new(0.0, 1.0).expect("standard normal");
    if df > 1e5 {
        return normal_range_cdf(q, k, &norm);
    }
    // S = sqrt(chi2_df / df) has density f_S(s) = 2 * (df/2)^(df/2) / Gamma(df/2) * s^(df-1) * exp(-df*s^2/2)
    // Integrate s around its mode s_0 = sqrt((df-1)/df) with +/- 8 * (1/sqrt(2*df))
    let log_const = (2.0_f64).ln() + 0.5 * df * (0.5 * df).ln() - ln_gamma(0.5 * df);
    let sd_s = (0.5 / df).sqrt();
    let s_min = (1.0 - 8.0 * sd_s).max(1e-6);
    let s_max = 1.0 + 10.0 * sd_s;
    let n_panels = 4usize;
    let step = (s_max - s_min) / n_panels as f64;
    let mut total = 0.0;
    for p in 0..n_panels {
        let a = s_min + p as f64 * step;
        let b = a + step;
        let mid = 0.5 * (a + b);
        let half = 0.5 * (b - a);
        for &(node, weight) in &GL16 {
            let s = mid + half * node;
            let log_pdf = log_const + (df - 1.0) * s.ln() - 0.5 * df * s * s;
            let pdf = log_pdf.exp();
            if pdf > 0.0 {
                total += weight * half * pdf * normal_range_cdf(q * s, k, &norm);
            }
        }
    }
    total.clamp(0.0, 1.0)
}

/// Tukey's Honestly Significant Difference (Tukey–Kramer for unequal group sizes) across all
/// pairs of `groups`, returning `(comparison, TestResult)` per pair.
pub fn tukey_hsd(groups: &[(&str, &[f64])]) -> OpsResult<Vec<(String, TestResult)>> {
    if groups.len() < 2 {
        return Err(OpsError::TooFew { op: "Tukey HSD (groups)", need: 2, got: groups.len() });
    }
    for (name, vals) in groups {
        if vals.is_empty() {
            return Err(OpsError::Parameter { op: "Tukey HSD", message: format!("group {name} has no values") });
        }
    }
    let k = groups.len();
    let total_n: usize = groups.iter().map(|(_, g)| g.len()).sum();
    if total_n <= k {
        return Err(OpsError::TooFew { op: "Tukey HSD", need: k + 1, got: total_n });
    }
    let df = (total_n - k) as f64;
    let means: Vec<f64> = groups.iter().map(|(_, g)| mean(g)).collect();
    let ss_within: f64 = groups
        .iter()
        .zip(&means)
        .map(|((_, g), &m)| g.iter().map(|v| (v - m).powi(2)).sum::<f64>())
        .sum();
    let mse = ss_within / df;

    let mut out = Vec::with_capacity(k * (k - 1) / 2);
    for i in 0..k {
        for j in (i + 1)..k {
            let diff = means[i] - means[j];
            let ni = groups[i].1.len() as f64;
            let nj = groups[j].1.len() as f64;
            let se = (0.5 * mse * (1.0 / ni + 1.0 / nj)).sqrt();
            let q = if se > 0.0 { diff.abs() / se } else { 0.0 };
            let p = studentized_range_sf(q, k, df);
            let mut res = TestResult::new("Tukey HSD", "q", q, p);
            res.df = Some(df);
            res.p_adjusted = Some(p);
            res.estimate = Some(diff);
            res.n = vec![groups[i].1.len(), groups[j].1.len()];
            out.push((format!("{} vs {}", groups[i].0, groups[j].0), res));
        }
    }
    Ok(out)
}

/// Tukey's HSD over `value` across the groups of `by`, returned as a result [`Table`].
pub fn tukey_hsd_table(table: &Table, value: &str, by: &[&str]) -> OpsResult<Table> {
    let groups = table.groups(value, by)?;
    let labels: Vec<String> = groups.iter().map(|g| g.label()).collect();
    let pairs: Vec<(&str, &[f64])> =
        labels.iter().zip(&groups).map(|(l, g)| (l.as_str(), g.values.as_slice())).collect();
    results_table(&tukey_hsd(&pairs)?)
}

/// Dunn's post-hoc pairwise rank-sum test (after Kruskal–Wallis), with tie correction and
/// `correction` applied to the pairwise p-values.
pub fn dunn(groups: &[(&str, &[f64])], correction: Correction) -> OpsResult<Vec<(String, TestResult)>> {
    if groups.len() < 2 {
        return Err(OpsError::TooFew { op: "Dunn's test (groups)", need: 2, got: groups.len() });
    }
    for (name, vals) in groups {
        if vals.is_empty() {
            return Err(OpsError::Parameter { op: "Dunn's test", message: format!("group {name} has no values") });
        }
    }
    let k = groups.len();
    let all: Vec<f64> = groups.iter().flat_map(|(_, g)| g.iter().copied()).collect();
    let n = all.len() as f64;
    let (ranks, ties) = rank_average(&all);
    let tie_term = tie_sum(&ties) / (12.0 * (n - 1.0));
    let base_var = n * (n + 1.0) / 12.0 - tie_term;

    let mut mean_ranks = Vec::with_capacity(k);
    let mut start = 0;
    for (_, g) in groups {
        let sum: f64 = ranks[start..start + g.len()].iter().sum();
        mean_ranks.push(sum / g.len() as f64);
        start += g.len();
    }

    let mut pairs = Vec::with_capacity(k * (k - 1) / 2);
    let mut raw_p = Vec::with_capacity(k * (k - 1) / 2);
    for i in 0..k {
        for j in (i + 1)..k {
            let ni = groups[i].1.len() as f64;
            let nj = groups[j].1.len() as f64;
            let se = (base_var * (1.0 / ni + 1.0 / nj)).sqrt();
            let z = if se > 0.0 { (mean_ranks[i] - mean_ranks[j]) / se } else { 0.0 };
            let p = z_p(z, Alternative::TwoSided);
            let mut res = TestResult::new("Dunn's test", "z", z, p);
            res.estimate = Some(mean_ranks[i] - mean_ranks[j]);
            res.n = vec![groups[i].1.len(), groups[j].1.len()];
            raw_p.push(p);
            pairs.push((format!("{} vs {}", groups[i].0, groups[j].0), res));
        }
    }
    let adjusted = adjust(&raw_p, correction)?;
    for ((_, res), p_adj) in pairs.iter_mut().zip(adjusted) {
        res.p_adjusted = Some(p_adj);
    }
    Ok(pairs)
}

/// Dunn's post-hoc test over `value` across the groups of `by`, returned as a result [`Table`].
pub fn dunn_table(table: &Table, value: &str, by: &[&str], correction: Correction) -> OpsResult<Table> {
    let groups = table.groups(value, by)?;
    let labels: Vec<String> = groups.iter().map(|g| g.label()).collect();
    let pairs: Vec<(&str, &[f64])> =
        labels.iter().zip(&groups).map(|(l, g)| (l.as_str(), g.values.as_slice())).collect();
    results_table(&dunn(&pairs, correction)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tukey_and_dunn_detect_separated_group() {
        let a = [1.0, 1.2, 0.9, 1.1, 1.0];
        let b = [1.1, 0.8, 1.0, 1.2, 0.9];
        let c = [5.0, 5.2, 4.9, 5.1, 5.0];
        let groups = [("a", &a[..]), ("b", &b[..]), ("c", &c[..])];

        let tukey = tukey_hsd(&groups).unwrap();
        assert_eq!(tukey.len(), 3);
        assert!(tukey[0].1.p_value > 0.5, "a vs b should not differ");
        assert!(tukey[1].1.p_value < 1e-4, "a vs c should differ strongly");
        assert!(tukey[2].1.p_value < 1e-4, "b vs c should differ strongly");

        let dunn_res = dunn(&groups, Correction::Holm).unwrap();
        assert_eq!(dunn_res.len(), 3);
        assert!(dunn_res[0].1.p_adjusted.unwrap() > 0.5);
        assert!(dunn_res[1].1.p_adjusted.unwrap() < 0.05);
    }
}
