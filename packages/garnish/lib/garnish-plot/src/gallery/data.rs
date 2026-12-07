//! What the gallery reads from a table: measures with their missing values left out (never read
//! as 0), groups in the order they first appear, totals per group, and correlations of
//! pairwise-complete rows from `garnish-ops`.

use garnish_core::Table;
use garnish_ops::correlation::pearson;
use garnish_ops::dist::Alternative;

use crate::error::{PlotError, PlotResult};

use super::Chart;

/// `column`'s finite values, in row order, missing ones as `None`.
pub fn measure(table: &Table, column: &str) -> PlotResult<Vec<Option<f64>>> {
    Ok(table.values(column)?.into_iter().map(|v| v.filter(|v| v.is_finite())).collect())
}

/// `column`'s finite values, the missing ones left out.
pub fn finite(table: &Table, column: &str) -> PlotResult<Vec<f64>> {
    Ok(measure(table, column)?.into_iter().flatten().collect())
}

/// `values` of each level of `group` (all in one, named `all`, without a group), levels in the
/// order they first appear; rows without a value or a level left out.
pub fn groups(table: &Table, values: &str, group: Option<&str>) -> PlotResult<Vec<(String, Vec<f64>)>> {
    let vals = measure(table, values)?;
    let levels = match group {
        Some(g) => table.labels(g)?,
        None => vec!["all".into(); vals.len()],
    };
    let mut out: Vec<(String, Vec<f64>)> = Vec::new();
    for (v, l) in vals.into_iter().zip(levels) {
        let Some(v) = v else { continue };
        if l.is_empty() {
            continue;
        }
        match out.iter_mut().find(|g| g.0 == l) {
            Some(g) => g.1.push(v),
            None => out.push((l, vec![v])),
        }
    }
    Ok(out)
}

/// What a category's size is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Total {
    /// The sum of the measure (parts of a whole).
    Sum,
    /// The mean of the measure (rankings).
    Mean,
}

/// Each level of the chart's group with its total of the measure, or its row count when the chart
/// has no measure.
pub fn totals(chart: &Chart, table: &Table, how: Total) -> PlotResult<Vec<(String, f64)>> {
    let group = chart.need_group(table)?;
    let out = match chart.y.as_deref().filter(|y| table.has(y)) {
        Some(y) => groups(table, y, Some(group))?
            .into_iter()
            .map(|(l, v)| {
                let sum: f64 = v.iter().sum();
                (l, if how == Total::Mean { sum / v.len() as f64 } else { sum })
            })
            .collect(),
        None => {
            let mut counts: Vec<(String, f64)> = Vec::new();
            for l in table.labels(group)?.into_iter().filter(|l| !l.is_empty()) {
                match counts.iter_mut().find(|c| c.0 == l) {
                    Some(c) => c.1 += 1.0,
                    None => counts.push((l, 1.0)),
                }
            }
            counts
        }
    };
    if out.is_empty() {
        return Err(PlotError::Figure("no rows with a group".into()));
    }
    Ok(out)
}

/// The shares of a whole need positive sizes.
pub fn shares(chart: &Chart, table: &Table) -> PlotResult<Vec<(String, f64)>> {
    let t = totals(chart, table, Total::Sum)?;
    if t.iter().any(|(_, v)| *v < 0.0) {
        return Err(PlotError::Figure(
            "parts of a whole cannot be negative: choose a measure ≥ 0 or none (counts)".into(),
        ));
    }
    let t: Vec<(String, f64)> = t.into_iter().filter(|(_, v)| *v > 0.0).collect();
    if t.is_empty() {
        return Err(PlotError::Figure("every part is 0".into()));
    }
    Ok(t)
}

/// The chart's measures (`columns`, else every numeric column), at most `max`; at least `min`.
pub fn columns(chart: &Chart, table: &Table, min: usize, max: usize) -> PlotResult<Vec<String>> {
    let mut cols: Vec<String> = chart.columns.iter().filter(|c| table.is_numeric(c)).cloned().collect();
    if cols.is_empty() {
        cols = table.names().into_iter().filter(|c| table.is_numeric(c)).collect();
    }
    cols.truncate(max);
    if cols.len() < min {
        return Err(PlotError::Figure(format!("choose at least {min} numeric columns")));
    }
    Ok(cols)
}

/// Pearson's r of `a` and `b` over the rows where both have a value; `None` below three such rows.
pub fn correlation(a: &[Option<f64>], b: &[Option<f64>]) -> Option<f64> {
    let (x, y): (Vec<f64>, Vec<f64>) = a.iter().zip(b).filter_map(|(a, b)| Some(((*a)?, (*b)?))).unzip();
    pearson(&x, &y, Alternative::TwoSided, 0.95).ok().and_then(|r| r.estimate).filter(|r| r.is_finite())
}

/// The correlation matrix of `columns` (pairwise-complete rows); 1 on the diagonal.
pub fn correlation_matrix(table: &Table, columns: &[String]) -> PlotResult<Vec<Vec<Option<f64>>>> {
    let series: Vec<Vec<Option<f64>>> = columns.iter().map(|c| measure(table, c)).collect::<PlotResult<_>>()?;
    let k = series.len();
    let mut m = vec![vec![None; k]; k];
    for i in 0..k {
        m[i][i] = Some(1.0);
        for j in (i + 1)..k {
            let r = correlation(&series[i], &series[j]);
            m[i][j] = r;
            m[j][i] = r;
        }
    }
    Ok(m)
}

/// The smallest and largest of `values` (a unit span when they are equal or there are none).
pub fn range(values: impl IntoIterator<Item = f64>) -> (f64, f64) {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in values {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if !lo.is_finite() {
        (0.0, 1.0)
    } else if hi - lo < 1e-12 {
        (lo - 0.5, hi + 0.5)
    } else {
        (lo, hi)
    }
}
