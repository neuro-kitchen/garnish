//! One-way analysis of variance: whether the means of several groups differ. Reports F, its two
//! degrees of freedom, the p-value and η² (the share of the variance the groups explain). Checked
//! against SciPy's `f_oneway`.

use garnish_core::Table;

use crate::describe::mean;
use crate::dist::f_sf;
use crate::result::TestResult;
use crate::{OpsError, OpsResult};

/// One-way ANOVA of `groups` (at least two, each with at least one value, more values than groups).
pub fn one_way(groups: &[&[f64]]) -> OpsResult<TestResult> {
    if groups.len() < 2 {
        return Err(OpsError::TooFew { op: "one-way ANOVA (groups)", need: 2, got: groups.len() });
    }
    if let Some(empty) = groups.iter().position(|g| g.is_empty()) {
        return Err(OpsError::Parameter { op: "one-way ANOVA", message: format!("group {empty} has no values") });
    }
    let k = groups.len() as f64;
    let n: usize = groups.iter().map(|g| g.len()).sum();
    if n as f64 <= k {
        return Err(OpsError::TooFew { op: "one-way ANOVA", need: groups.len() + 1, got: n });
    }
    let all: Vec<f64> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let grand = mean(&all);
    let between: f64 = groups.iter().map(|g| g.len() as f64 * (mean(g) - grand).powi(2)).sum();
    let within: f64 = groups
        .iter()
        .map(|g| {
            let m = mean(g);
            g.iter().map(|v| (v - m).powi(2)).sum::<f64>()
        })
        .sum();
    let (df1, df2) = (k - 1.0, n as f64 - k);
    let f = (between / df1) / (within / df2);
    let mut result = TestResult::new("one-way ANOVA", "F", f, f_sf(f, df1, df2));
    result.df = Some(df1);
    result.df2 = Some(df2);
    result.effect = Some(("η²".into(), between / (between + within)));
    result.n = groups.iter().map(|g| g.len()).collect();
    Ok(result)
}

/// Welch's one-way ANOVA: whether the means of several groups differ when their variances may
/// not (Welch 1951). Reports F, its two degrees of freedom (the second fractional), the p-value and
/// η² (from the ordinary sums of squares). Each group needs at least two values and some spread.
pub fn welch(groups: &[&[f64]]) -> OpsResult<TestResult> {
    if groups.len() < 2 {
        return Err(OpsError::TooFew { op: "Welch's ANOVA (groups)", need: 2, got: groups.len() });
    }
    if let Some(small) = groups.iter().position(|g| g.len() < 2) {
        return Err(OpsError::Parameter {
            op: "Welch's ANOVA",
            message: format!("group {small} has fewer than 2 values"),
        });
    }
    let k = groups.len() as f64;
    let stats: Vec<(f64, f64, f64)> = groups
        .iter()
        .map(|g| {
            let n = g.len() as f64;
            let m = mean(g);
            let var = g.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (n - 1.0);
            (n, m, var)
        })
        .collect();
    if let Some(flat) = stats.iter().position(|s| s.2 <= 0.0) {
        return Err(OpsError::Parameter {
            op: "Welch's ANOVA",
            message: format!("group {flat} has no spread (all values equal)"),
        });
    }
    let w: Vec<f64> = stats.iter().map(|(n, _, v)| n / v).collect();
    let sw: f64 = w.iter().sum();
    let mw: f64 = w.iter().zip(&stats).map(|(w, s)| w * s.1).sum::<f64>() / sw;
    let a: f64 = w.iter().zip(&stats).map(|(w, s)| w * (s.1 - mw).powi(2)).sum::<f64>() / (k - 1.0);
    let tmp: f64 = w.iter().zip(&stats).map(|(w, s)| (1.0 - w / sw).powi(2) / (s.0 - 1.0)).sum();
    let b = 1.0 + 2.0 * (k - 2.0) / (k * k - 1.0) * tmp;
    let f = a / b;
    let (df1, df2) = (k - 1.0, (k * k - 1.0) / (3.0 * tmp));
    let mut result = TestResult::new("Welch's ANOVA", "F", f, f_sf(f, df1, df2));
    result.df = Some(df1);
    result.df2 = Some(df2);
    // η² from the ordinary sums of squares: the share of the variance the groups explain
    let all: Vec<f64> = groups.iter().flat_map(|g| g.iter().copied()).collect();
    let grand = mean(&all);
    let between: f64 = stats.iter().map(|(n, m, _)| n * (m - grand).powi(2)).sum();
    let total: f64 = all.iter().map(|v| (v - grand).powi(2)).sum();
    if total > 0.0 {
        result.effect = Some(("η²".into(), between / total));
    }
    result.n = groups.iter().map(|g| g.len()).collect();
    Ok(result)
}

/// Welch's ANOVA of `value` across the groups of the `by` columns.
pub fn welch_table(table: &Table, value: &str, by: &[&str]) -> OpsResult<TestResult> {
    let groups = table.groups(value, by)?;
    let slices: Vec<&[f64]> = groups.iter().map(|g| g.values.as_slice()).collect();
    welch(&slices)
}

/// One-way ANOVA of `value` across the groups of the `by` columns.
pub fn one_way_table(table: &Table, value: &str, by: &[&str]) -> OpsResult<TestResult> {
    let groups = table.groups(value, by)?;
    let slices: Vec<&[f64]> = groups.iter().map(|g| g.values.as_slice()).collect();
    one_way(&slices)
}

/// Results of a two-way factorial ANOVA (Factor A, Factor B, and A × B interaction).
#[derive(Debug, Clone, PartialEq)]
pub struct TwoWayAnova {
    pub factor_a: TestResult,
    pub factor_b: TestResult,
    pub interaction: TestResult,
}

/// Two-way ANOVA over a grid `cells[a][b]` (at least 2 levels per factor, non-empty cells, and
/// replicates for residual error). Reports F, df, p-value, and partial η² for each effect.
pub fn two_way(cells: &[&[&[f64]]]) -> OpsResult<TwoWayAnova> {
    let a_levels = cells.len();
    if a_levels < 2 {
        return Err(OpsError::TooFew { op: "two-way ANOVA (factor A levels)", need: 2, got: a_levels });
    }
    let b_levels = cells[0].len();
    if b_levels < 2 {
        return Err(OpsError::TooFew { op: "two-way ANOVA (factor B levels)", need: 2, got: b_levels });
    }
    let mut total_n = 0usize;
    let mut total_sum = 0.0;
    for (ai, row) in cells.iter().enumerate() {
        if row.len() != b_levels {
            return Err(OpsError::Parameter {
                op: "two-way ANOVA",
                message: format!("factor A level {ai} has {} B levels, expected {b_levels}", row.len()),
            });
        }
        for (bi, cell) in row.iter().enumerate() {
            if cell.is_empty() {
                return Err(OpsError::Parameter {
                    op: "two-way ANOVA",
                    message: format!("cell ({ai}, {bi}) is empty"),
                });
            }
            total_n += cell.len();
            total_sum += cell.iter().sum::<f64>();
        }
    }
    let num_cells = a_levels * b_levels;
    if total_n <= num_cells {
        return Err(OpsError::TooFew { op: "two-way ANOVA (replicates)", need: num_cells + 1, got: total_n });
    }
    let grand = total_sum / total_n as f64;

    let mut a_means = vec![0.0; a_levels];
    let mut a_counts = vec![0usize; a_levels];
    let mut b_means = vec![0.0; b_levels];
    let mut b_counts = vec![0usize; b_levels];
    let mut cell_means = vec![vec![0.0; b_levels]; a_levels];
    let mut ss_within = 0.0;

    for (ai, row) in cells.iter().enumerate() {
        for (bi, cell) in row.iter().enumerate() {
            let cm = mean(cell);
            cell_means[ai][bi] = cm;
            a_means[ai] += cell.iter().sum::<f64>();
            a_counts[ai] += cell.len();
            b_means[bi] += cell.iter().sum::<f64>();
            b_counts[bi] += cell.len();
            ss_within += cell.iter().map(|v| (v - cm).powi(2)).sum::<f64>();
        }
    }
    for ai in 0..a_levels {
        a_means[ai] /= a_counts[ai] as f64;
    }
    for bi in 0..b_levels {
        b_means[bi] /= b_counts[bi] as f64;
    }

    let ss_a: f64 = (0..a_levels).map(|ai| a_counts[ai] as f64 * (a_means[ai] - grand).powi(2)).sum();
    let ss_b: f64 = (0..b_levels).map(|bi| b_counts[bi] as f64 * (b_means[bi] - grand).powi(2)).sum();
    let mut ss_cells = 0.0;
    for (ai, row) in cells.iter().enumerate() {
        for (bi, cell) in row.iter().enumerate() {
            ss_cells += cell.len() as f64 * (cell_means[ai][bi] - grand).powi(2);
        }
    }
    let ss_ab = (ss_cells - ss_a - ss_b).max(0.0);

    let df_a = (a_levels - 1) as f64;
    let df_b = (b_levels - 1) as f64;
    let df_ab = df_a * df_b;
    let df_err = (total_n - num_cells) as f64;
    let ms_err = ss_within / df_err;

    let make = |label: &str, ss: f64, df1: f64| {
        let f = (ss / df1) / ms_err;
        let mut r = TestResult::new(label, "F", f, f_sf(f, df1, df_err));
        r.df = Some(df1);
        r.df2 = Some(df_err);
        r.effect = Some(("partial η²".into(), ss / (ss + ss_within)));
        r.n = vec![total_n];
        r
    };

    Ok(TwoWayAnova {
        factor_a: make("two-way ANOVA (factor A)", ss_a, df_a),
        factor_b: make("two-way ANOVA (factor B)", ss_b, df_b),
        interaction: make("two-way ANOVA (interaction A×B)", ss_ab, df_ab),
    })
}

/// One-way repeated-measures ANOVA over `subjects[s][c]` ($N$ subjects × $k$ conditions).
/// Returns the condition effect `TestResult` and the Greenhouse–Geisser sphericity estimate $\varepsilon$.
pub fn repeated_measures(subjects: &[&[f64]]) -> OpsResult<(TestResult, f64)> {
    let n = subjects.len();
    if n < 2 {
        return Err(OpsError::TooFew { op: "repeated-measures ANOVA (subjects)", need: 2, got: n });
    }
    let k = subjects[0].len();
    if k < 2 {
        return Err(OpsError::TooFew { op: "repeated-measures ANOVA (conditions)", need: 2, got: k });
    }
    for (si, row) in subjects.iter().enumerate() {
        if row.len() != k {
            return Err(OpsError::Parameter {
                op: "repeated-measures ANOVA",
                message: format!("subject {si} has {} conditions, expected {k}", row.len()),
            });
        }
    }
    let grand: f64 = subjects.iter().flat_map(|r| r.iter()).sum::<f64>() / (n * k) as f64;
    let subj_means: Vec<f64> = subjects.iter().map(|r| mean(r)).collect();
    let cond_means: Vec<f64> = (0..k).map(|c| subjects.iter().map(|r| r[c]).sum::<f64>() / n as f64).collect();

    let ss_cond: f64 = cond_means.iter().map(|&cm| n as f64 * (cm - grand).powi(2)).sum();
    let mut ss_err = 0.0;
    for s in 0..n {
        for c in 0..k {
            let resid = subjects[s][c] - subj_means[s] - cond_means[c] + grand;
            ss_err += resid * resid;
        }
    }
    let df_cond = (k - 1) as f64;
    let df_err = ((n - 1) * (k - 1)) as f64;
    let f = (ss_cond / df_cond) / (ss_err / df_err);

    // Greenhouse-Geisser epsilon from the double-centered covariance matrix
    let mut cov = vec![vec![0.0; k]; k];
    for a in 0..k {
        for b in 0..k {
            let s: f64 = (0..n).map(|i| (subjects[i][a] - cond_means[a]) * (subjects[i][b] - cond_means[b])).sum();
            cov[a][b] = s / (n - 1) as f64;
        }
    }
    let cov_grand = cov.iter().flat_map(|r| r.iter()).sum::<f64>() / (k * k) as f64;
    let row_means: Vec<f64> = cov.iter().map(|r| r.iter().sum::<f64>() / k as f64).collect();
    let mut trace = 0.0;
    let mut sum_sq = 0.0;
    for a in 0..k {
        for b in 0..k {
            let dc = cov[a][b] - row_means[a] - row_means[b] + cov_grand;
            if a == b {
                trace += dc;
            }
            sum_sq += dc * dc;
        }
    }
    let gg_epsilon = if sum_sq > 0.0 { (trace * trace / (df_cond * sum_sq)).clamp(1.0 / df_cond, 1.0) } else { 1.0 };

    let mut res = TestResult::new("repeated-measures ANOVA", "F", f, f_sf(f, df_cond, df_err));
    res.df = Some(df_cond);
    res.df2 = Some(df_err);
    res.effect = Some(("partial η²".into(), ss_cond / (ss_cond + ss_err)));
    res.n = vec![n, k];
    Ok((res, gg_epsilon))
}

#[cfg(test)]
mod welch_tests {
    use super::*;

    #[test]
    fn welch_anova_of_two_groups_is_welch_t_squared() {
        let a = [5.1, 4.9, 6.2, 5.8, 6.0, 5.5, 5.3];
        let b = [6.9, 7.4, 8.8, 7.1, 9.3, 6.5, 8.0, 7.7];
        let w = welch(&[&a, &b]).unwrap();
        let t = crate::ttest::two_sample(&a, &b, false, crate::ttest::TTest::default()).unwrap();
        assert!((w.statistic - t.statistic.powi(2)).abs() < 1e-9, "{} vs {}", w.statistic, t.statistic.powi(2));
        assert!((w.p_value - t.p_value).abs() < 1e-9);
        assert!((w.df2.unwrap() - t.df.unwrap()).abs() < 1e-9);
        let c = [12.0, 3.0, 9.5, 15.2, 1.1, 7.7];
        let w3 = welch(&[&a, &b, &c]).unwrap();
        let o3 = one_way(&[&a, &b, &c]).unwrap();
        assert!(w3.df2.unwrap() < o3.df2.unwrap());
        assert!(w3.statistic.is_finite() && w3.p_value > 0.0 && w3.p_value < 1.0);
    }
}
