//! Descriptive statistics: what every figure's error bars and every table of results start from.
//! Quantiles are type 7 (linear between order statistics: NumPy's and R's default), so a median or
//! a quartile is the number a scientist gets elsewhere; the confidence interval of the mean uses
//! Student's t.

use garnish_core::{ColumnData, Table};
use serde::{Deserialize, Serialize};

use crate::dist::t_quantile;
use crate::{OpsError, OpsResult};

/// The description of one group of values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    pub n: usize,
    /// Values left out (missing or not a number).
    pub missing: usize,
    pub mean: f64,
    /// Sample standard deviation (n − 1); NaN for one value.
    pub sd: f64,
    /// Standard error of the mean.
    pub sem: f64,
    /// The confidence interval of the mean (Student's t), at [`Describe::confidence`].
    pub ci_low: f64,
    pub ci_high: f64,
    pub median: f64,
    pub q1: f64,
    pub q3: f64,
    pub min: f64,
    pub max: f64,
}

/// Settings of [`summarize`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Describe {
    /// Confidence level of the interval of the mean.
    pub confidence: f64,
}

impl Default for Describe {
    fn default() -> Self {
        Self { confidence: 0.95 }
    }
}

/// The arithmetic mean.
pub fn mean(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

/// The sample variance (n − 1 in the denominator), by two passes (stable for large offsets).
pub fn variance(values: &[f64]) -> f64 {
    let m = mean(values);
    values.iter().map(|v| (v - m) * (v - m)).sum::<f64>() / (values.len() as f64 - 1.0)
}

/// The `p` quantile (0–1) of values already sorted, type 7: linear between order statistics.
pub fn quantile_sorted(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    let h = (sorted.len() - 1) as f64 * p.clamp(0.0, 1.0);
    let (lo, hi) = (h.floor() as usize, h.ceil() as usize);
    sorted[lo] + (h - lo as f64) * (sorted[hi] - sorted[lo])
}

/// The description of `values` (finite values only: missing ones are counted by the caller and
/// passed as `missing`).
pub fn summarize(values: &[f64], missing: usize, settings: Describe) -> OpsResult<Summary> {
    if values.is_empty() {
        return Err(OpsError::TooFew { op: "describe", need: 1, got: 0 });
    }
    if !(0.0..1.0).contains(&settings.confidence) || settings.confidence == 0.0 {
        return Err(OpsError::Parameter {
            op: "describe",
            message: format!("confidence {} is not between 0 and 1", settings.confidence),
        });
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = values.len();
    let mean = mean(values);
    let sd = if n > 1 { variance(values).sqrt() } else { f64::NAN };
    let sem = sd / (n as f64).sqrt();
    let half = if n > 1 { t_quantile(0.5 + settings.confidence / 2.0, (n - 1) as f64) * sem } else { f64::NAN };
    Ok(Summary {
        n,
        missing,
        mean,
        sd,
        sem,
        ci_low: mean - half,
        ci_high: mean + half,
        median: quantile_sorted(&sorted, 0.5),
        q1: quantile_sorted(&sorted, 0.25),
        q3: quantile_sorted(&sorted, 0.75),
        min: sorted[0],
        max: sorted[n - 1],
    })
}

/// The description of `value` in `table` per group of the `by` columns: one row per group, the
/// grouping columns first, then `n`, `missing`, `mean`, `sd`, `sem`, `ci_low`, `ci_high`, `median`,
/// `q1`, `q3`, `min`, `max`.
pub fn describe_table(table: &Table, value: &str, by: &[&str], settings: Describe) -> OpsResult<Table> {
    let groups = table.groups(value, by)?;
    let mut keys: Vec<Vec<String>> = vec![Vec::new(); by.len()];
    let mut rows = Vec::with_capacity(groups.len());
    for group in &groups {
        for (column, part) in keys.iter_mut().zip(&group.key) {
            column.push(part.clone());
        }
        rows.push(summarize(&group.values, group.missing, settings)?);
    }
    let numbers = |f: fn(&Summary) -> f64| ColumnData::F64(rows.iter().map(f).collect());
    let mut columns: Vec<(&str, ColumnData)> = by.iter().copied().zip(keys.into_iter().map(ColumnData::Text)).collect();
    columns.push(("n", ColumnData::U64(rows.iter().map(|r| r.n as u64).collect())));
    columns.push(("missing", ColumnData::U64(rows.iter().map(|r| r.missing as u64).collect())));
    for (name, f) in [
        ("mean", (|r: &Summary| r.mean) as fn(&Summary) -> f64),
        ("sd", |r| r.sd),
        ("sem", |r| r.sem),
        ("ci_low", |r| r.ci_low),
        ("ci_high", |r| r.ci_high),
        ("median", |r| r.median),
        ("q1", |r| r.q1),
        ("q3", |r| r.q3),
        ("min", |r| r.min),
        ("max", |r| r.max),
    ] {
        columns.push((name, numbers(f)));
    }
    Ok(Table::from_columns(columns)?)
}
