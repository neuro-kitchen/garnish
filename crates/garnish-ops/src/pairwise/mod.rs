//! Pairwise comparisons: every pair of groups compared by one test, the p-values adjusted for the
//! number of pairs. The post hoc step after an ANOVA or a Kruskal–Wallis test (Tukey's and Dunn's
//! tests come later; pairwise Welch t-tests or Mann–Whitney tests with Holm's correction are the
//! usual alternative).

use garnish_core::Table;
use serde::{Deserialize, Serialize};

use crate::corrections::{Correction, adjust};
use crate::dist::Alternative;
use crate::nonparametric::mann_whitney;
use crate::result::{TestResult, results_table};
use crate::ttest::{TTest, two_sample};
use crate::{OpsError, OpsResult};

/// The test each pair gets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PairTest {
    /// Welch's t-test (no equal-variance assumption).
    #[default]
    Welch,
    /// Student's t-test (equal variances).
    Student,
    /// Mann–Whitney U.
    MannWhitney,
}

/// Settings of [`pairwise`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Pairwise {
    pub test: PairTest,
    pub correction: Correction,
}

/// Every pair of `groups` (label, values), in order (first with second, first with third, …),
/// with the adjusted p-values. Comparisons are named `a vs b`.
pub fn pairwise(groups: &[(String, Vec<f64>)], settings: Pairwise) -> OpsResult<Vec<(String, TestResult)>> {
    if groups.len() < 2 {
        return Err(OpsError::TooFew { op: "pairwise comparisons (groups)", need: 2, got: groups.len() });
    }
    let mut results = Vec::new();
    for i in 0..groups.len() {
        for j in i + 1..groups.len() {
            let (a, b) = (&groups[i].1, &groups[j].1);
            let result = match settings.test {
                PairTest::Welch => two_sample(a, b, false, TTest::default())?,
                PairTest::Student => two_sample(a, b, true, TTest::default())?,
                PairTest::MannWhitney => mann_whitney(a, b, Alternative::TwoSided)?,
            };
            results.push((format!("{} vs {}", groups[i].0, groups[j].0), result));
        }
    }
    let p: Vec<f64> = results.iter().map(|(_, r)| r.p_value).collect();
    for ((_, result), adjusted) in results.iter_mut().zip(adjust(&p, settings.correction)) {
        result.p_adjusted = Some(adjusted);
    }
    Ok(results)
}

/// [`pairwise`] over the groups of `value` by the `by` columns of `table`, as a results table.
pub fn pairwise_table(table: &Table, value: &str, by: &[&str], settings: Pairwise) -> OpsResult<Table> {
    let groups: Vec<(String, Vec<f64>)> = table.groups(value, by)?.into_iter().map(|g| (g.label(), g.values)).collect();
    results_table(&pairwise(&groups, settings)?)
}
