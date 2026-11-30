//! What a test answers, the same for every test, and a table of them.

use garnish_core::{ColumnData, Table};
use serde::{Deserialize, Serialize};

use crate::OpsResult;
use crate::dist::Alternative;

/// A test's answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TestResult {
    /// Which test (`Welch's t-test`).
    pub test: String,
    /// The statistic's name (`t`, `F`, `U`, `H`).
    pub statistic_name: String,
    pub statistic: f64,
    /// Degrees of freedom (the numerator's for F); `None` for tests without.
    pub df: Option<f64>,
    /// The denominator's degrees of freedom (F).
    pub df2: Option<f64>,
    pub p_value: f64,
    /// The p-value adjusted for multiple comparisons, when the test was one of several.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub p_adjusted: Option<f64>,
    pub alternative: Alternative,
    /// What the test estimates (a mean, a difference of means), with its confidence interval.
    pub estimate: Option<f64>,
    pub ci: Option<(f64, f64)>,
    /// An effect size, named (`Cohen's d`, `η²`, `r`).
    pub effect: Option<(String, f64)>,
    /// The sample sizes.
    pub n: Vec<usize>,
}

impl TestResult {
    pub(crate) fn new(test: &str, statistic_name: &str, statistic: f64, p_value: f64) -> Self {
        Self {
            test: test.into(),
            statistic_name: statistic_name.into(),
            statistic,
            df: None,
            df2: None,
            p_value,
            p_adjusted: None,
            alternative: Alternative::TwoSided,
            estimate: None,
            ci: None,
            effect: None,
            n: Vec::new(),
        }
    }
}

/// One row per result: `comparison` (what was compared, e.g. `ko vs wt`), `test`, `statistic_name`,
/// `statistic`, `df`, `df2`, `p_value`, `p_adjusted`, `estimate`, `ci_low`, `ci_high`, `effect_name`, `effect`,
/// `n` (sizes joined: `12, 14`). Missing numbers are NaN, missing names empty.
pub fn results_table(rows: &[(String, TestResult)]) -> OpsResult<Table> {
    let number = |f: &dyn Fn(&TestResult) -> Option<f64>| {
        ColumnData::F64(rows.iter().map(|(_, r)| f(r).unwrap_or(f64::NAN)).collect())
    };
    let text = |f: &dyn Fn(&TestResult) -> String| ColumnData::Text(rows.iter().map(|(_, r)| f(r)).collect());
    Ok(Table::from_columns(vec![
        ("comparison", ColumnData::Text(rows.iter().map(|(c, _)| c.clone()).collect())),
        ("test", text(&|r| r.test.clone())),
        ("statistic_name", text(&|r| r.statistic_name.clone())),
        ("statistic", number(&|r| Some(r.statistic))),
        ("df", number(&|r| r.df)),
        ("df2", number(&|r| r.df2)),
        ("p_value", number(&|r| Some(r.p_value))),
        ("p_adjusted", number(&|r| r.p_adjusted)),
        ("estimate", number(&|r| r.estimate)),
        ("ci_low", number(&|r| r.ci.map(|c| c.0))),
        ("ci_high", number(&|r| r.ci.map(|c| c.1))),
        ("effect_name", text(&|r| r.effect.as_ref().map(|e| e.0.clone()).unwrap_or_default())),
        ("effect", number(&|r| r.effect.as_ref().map(|e| e.1))),
        ("n", text(&|r| r.n.iter().map(usize::to_string).collect::<Vec<_>>().join(", "))),
    ])?)
}
