//! Survival analysis:
//! - **Kaplan–Meier** (`kaplan_meier`): product-limit survival curve with Greenwood standard
//!   errors, log-log confidence intervals, and median survival time.
//! - **Log-rank test** (`log_rank`): Mantel–Haenszel test comparing two survival curves ($\chi^2$,
//!   $df = 1$).

use garnish_core::{ColumnData, Table};
use serde::{Deserialize, Serialize};
use statrs::distribution::{ContinuousCDF, Normal};

use crate::dist::chi2_sf;
use crate::result::TestResult;
use crate::{OpsError, OpsResult};

/// One step of a Kaplan–Meier curve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KmPoint {
    pub time: f64,
    pub at_risk: usize,
    pub events: usize,
    pub censored: usize,
    pub survival: f64,
    pub se: f64,
    pub ci_low: f64,
    pub ci_high: f64,
}

/// Complete Kaplan–Meier survival curve.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KaplanMeier {
    pub points: Vec<KmPoint>,
    pub median_survival: Option<f64>,
    pub n: usize,
    pub total_events: usize,
}

impl KaplanMeier {
    /// Convert the curve into a [`Table`] (`time`, `at_risk`, `events`, `censored`, `survival`,
    /// `se`, `ci_low`, `ci_high`).
    pub fn to_table(&self) -> OpsResult<Table> {
        Ok(Table::from_columns(vec![
            ("time", ColumnData::F64(self.points.iter().map(|p| p.time).collect())),
            ("at_risk", ColumnData::U64(self.points.iter().map(|p| p.at_risk as u64).collect())),
            ("events", ColumnData::U64(self.points.iter().map(|p| p.events as u64).collect())),
            ("censored", ColumnData::U64(self.points.iter().map(|p| p.censored as u64).collect())),
            ("survival", ColumnData::F64(self.points.iter().map(|p| p.survival).collect())),
            ("se", ColumnData::F64(self.points.iter().map(|p| p.se).collect())),
            ("ci_low", ColumnData::F64(self.points.iter().map(|p| p.ci_low).collect())),
            ("ci_high", ColumnData::F64(self.points.iter().map(|p| p.ci_high).collect())),
        ])?)
    }
}

/// Kaplan–Meier product-limit survival estimator.
/// `events[i] == true` indicates an observed event; `false` indicates right-censoring.
pub fn kaplan_meier(times: &[f64], events: &[bool], confidence: f64) -> OpsResult<KaplanMeier> {
    if times.len() != events.len() {
        return Err(OpsError::Parameter {
            op: "Kaplan–Meier",
            message: format!("times ({}) and events ({}) must have equal length", times.len(), events.len()),
        });
    }
    if times.is_empty() {
        return Err(OpsError::TooFew { op: "Kaplan–Meier", need: 1, got: 0 });
    }
    if !(0.0 < confidence && confidence < 1.0) {
        return Err(OpsError::Parameter {
            op: "Kaplan–Meier",
            message: format!("confidence must lie in (0, 1), got {confidence}"),
        });
    }
    let z = Normal::new(0.0, 1.0).expect("standard normal").inverse_cdf(0.5 + 0.5 * confidence);

    let mut pairs: Vec<(f64, bool)> = times.iter().copied().zip(events.iter().copied()).collect();
    pairs.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut points = Vec::new();
    let mut at_risk = pairs.len();
    let mut survival = 1.0;
    let mut greenwood_sum = 0.0;
    let mut total_events = 0usize;
    let mut median_survival = None;

    let mut i = 0;
    while i < pairs.len() {
        let t = pairs[i].0;
        let mut d = 0usize;
        let mut c = 0usize;
        while i < pairs.len() && pairs[i].0 == t {
            if pairs[i].1 {
                d += 1;
            } else {
                c += 1;
            }
            i += 1;
        }
        let n_i = at_risk;
        if d > 0 {
            total_events += d;
            survival *= 1.0 - d as f64 / n_i as f64;
            if n_i > d {
                greenwood_sum += d as f64 / (n_i as f64 * (n_i - d) as f64);
            }
        }
        let se = survival * greenwood_sum.sqrt();
        let (ci_low, ci_high) = if survival <= 0.0 || survival >= 1.0 || greenwood_sum == 0.0 {
            (survival, survival)
        } else {
            // Log-log transform keeps intervals inside [0, 1]
            let s_ln = (-survival.ln()).ln();
            let se_ll = (greenwood_sum / (survival.ln().powi(2))).sqrt();
            let lo = (-(s_ln + z * se_ll).exp()).exp().clamp(0.0, 1.0);
            let hi = (-(s_ln - z * se_ll).exp()).exp().clamp(0.0, 1.0);
            (lo, hi)
        };
        if median_survival.is_none() && survival <= 0.5 {
            median_survival = Some(t);
        }
        points.push(KmPoint { time: t, at_risk: n_i, events: d, censored: c, survival, se, ci_low, ci_high });
        at_risk -= d + c;
    }

    Ok(KaplanMeier { points, median_survival, n: pairs.len(), total_events })
}

/// Mantel–Haenszel log-rank test comparing two survival groups.
pub fn log_rank(
    times_a: &[f64],
    events_a: &[bool],
    times_b: &[f64],
    events_b: &[bool],
) -> OpsResult<TestResult> {
    if times_a.len() != events_a.len() || times_b.len() != events_b.len() {
        return Err(OpsError::Parameter {
            op: "log-rank test",
            message: "times and events lengths must match within each group".into(),
        });
    }
    if times_a.is_empty() || times_b.is_empty() {
        return Err(OpsError::TooFew { op: "log-rank test", need: 1, got: times_a.len().min(times_b.len()) });
    }
    let mut all: Vec<(f64, bool, bool)> = Vec::with_capacity(times_a.len() + times_b.len());
    for (&t, &e) in times_a.iter().zip(events_a) {
        all.push((t, e, true));
    }
    for (&t, &e) in times_b.iter().zip(events_b) {
        all.push((t, e, false));
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut n_a = times_a.len() as f64;
    let mut n_b = times_b.len() as f64;
    let mut obs_a = 0.0;
    let mut exp_a = 0.0;
    let mut var_a = 0.0;

    let mut i = 0;
    while i < all.len() {
        let t = all[i].0;
        let (mut d_a, mut d_b, mut c_a, mut c_b) = (0.0, 0.0, 0.0, 0.0);
        while i < all.len() && all[i].0 == t {
            match (all[i].2, all[i].1) {
                (true, true) => d_a += 1.0,
                (true, false) => c_a += 1.0,
                (false, true) => d_b += 1.0,
                (false, false) => c_b += 1.0,
            }
            i += 1;
        }
        let d = d_a + d_b;
        let n = n_a + n_b;
        if d > 0.0 && n > 1.0 {
            let e_a = n_a * d / n;
            let v = n_a * n_b * d * (n - d) / (n * n * (n - 1.0));
            obs_a += d_a;
            exp_a += e_a;
            var_a += v;
        }
        n_a -= d_a + c_a;
        n_b -= d_b + c_b;
    }

    let chi2 = if var_a > 0.0 { (obs_a - exp_a).powi(2) / var_a } else { 0.0 };
    let mut res = TestResult::new("Log-rank test", "χ²", chi2, chi2_sf(chi2, 1.0));
    res.df = Some(1.0);
    res.n = vec![times_a.len(), times_b.len()];
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kaplan_meier_and_log_rank_work() {
        let ta = [1.0, 2.0, 3.0, 4.0, 5.0];
        let ea = [true, true, true, true, true];
        let km = kaplan_meier(&ta, &ea, 0.95).unwrap();
        assert_eq!(km.median_survival, Some(3.0));
        assert!((km.points.last().unwrap().survival - 0.0).abs() < 1e-12);

        let tb = [10.0, 12.0, 14.0, 16.0, 18.0];
        let eb = [true, false, true, false, true];
        let lr = log_rank(&ta, &ea, &tb, &eb).unwrap();
        assert!(lr.p_value < 0.02);
    }
}
