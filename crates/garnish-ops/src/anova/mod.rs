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

/// One-way ANOVA of `value` across the groups of the `by` columns.
pub fn one_way_table(table: &Table, value: &str, by: &[&str]) -> OpsResult<TestResult> {
    let groups = table.groups(value, by)?;
    let slices: Vec<&[f64]> = groups.iter().map(|g| g.values.as_slice()).collect();
    one_way(&slices)
}
