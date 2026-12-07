//! Annotations computed from the data: significance brackets from the analysis' own pairwise
//! comparisons ([`garnish_ops::pairwise`]), so a bracket's p-value is the one the test reports.

use garnish_core::Table;
pub use garnish_ops::corrections::Correction;
use garnish_ops::pairwise::pairwise;
pub use garnish_ops::pairwise::{PairTest, Pairwise};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::error::{PlotError, PlotResult};
use crate::spec::Bracket;

/// How a bracket is labelled.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BracketLabel {
    /// `ns`, `*` (p < 0.05), `**` (< 0.01), `***` (< 0.001), `****` (< 0.0001).
    #[default]
    Stars,
    /// `p = 0.0042`, or `p < 0.0001`.
    ExactP,
}

impl BracketLabel {
    /// The label of adjusted p-value `p`.
    pub fn label(self, p: f64) -> String {
        match self {
            Self::Stars => match p {
                p if p < 0.0001 => "****".into(),
                p if p < 0.001 => "***".into(),
                p if p < 0.01 => "**".into(),
                p if p < 0.05 => "*".into(),
                _ => "ns".into(),
            },
            Self::ExactP if p < 0.0001 => "p < 0.0001".into(),
            Self::ExactP => format!("p = {p:.4}"),
        }
    }
}

/// A bracket for every pair of the groups of `by`, labelled with `value`'s pairwise comparison
/// (`settings`: the test and the correction; Welch's t-test with Holm's by default). Groups in the
/// order they first appear (the x axis' order). None for one group or more than `max_groups`
/// (the brackets would not fit).
pub fn significance_brackets(
    table: &Table,
    value: &str,
    by: &str,
    settings: Pairwise,
    label: BracketLabel,
    max_groups: usize,
) -> PlotResult<Vec<Bracket>> {
    let values = table.values(value).map_err(|e| PlotError::Figure(e.to_string()))?;
    let levels = table.labels(by).map_err(|e| PlotError::Figure(e.to_string()))?;
    let mut groups: Vec<(String, Vec<f64>)> = Vec::new();
    for (v, l) in values.into_iter().zip(levels) {
        let Some(v) = v.filter(|v| v.is_finite()) else { continue };
        if l.is_empty() {
            continue;
        }
        match groups.iter_mut().find(|g| g.0 == l) {
            Some(g) => g.1.push(v),
            None => groups.push((l, vec![v])),
        }
    }
    // A group of one cannot be compared
    groups.retain(|g| g.1.len() >= 2);
    if groups.len() < 2 || groups.len() > max_groups {
        return Ok(Vec::new());
    }
    let results = pairwise(&groups, settings).map_err(|e| PlotError::Figure(e.to_string()))?;
    // `pairwise` gives the pairs in order: first with second, first with third, …
    let pairs = (0..groups.len()).flat_map(|i| ((i + 1)..groups.len()).map(move |j| (i, j)));
    Ok(pairs
        .zip(results)
        .map(|((i, j), (_, r))| Bracket {
            start: groups[i].0.clone(),
            end: groups[j].0.clone(),
            label: label.label(r.p_adjusted.unwrap_or(r.p_value)),
            y: None,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use garnish_core::ColumnData;

    #[test]
    fn labels() {
        assert_eq!(BracketLabel::Stars.label(0.03), "*");
        assert_eq!(BracketLabel::Stars.label(0.2), "ns");
        assert_eq!(BracketLabel::ExactP.label(0.00421), "p = 0.0042");
        assert_eq!(BracketLabel::ExactP.label(1e-6), "p < 0.0001");
    }

    #[test]
    fn brackets_carry_the_pairwise_p_values() {
        let t = Table::from_columns(vec![
            (
                "g",
                ColumnData::Text(
                    ["a", "a", "a", "a", "b", "b", "b", "b", "c", "c", "c", "c"].map(String::from).to_vec(),
                ),
            ),
            ("y", ColumnData::F64(vec![1.0, 1.2, 0.9, 1.1, 3.0, 3.2, 2.9, 3.1, 1.05, 1.15, 0.95, 1.0])),
        ])
        .unwrap();
        let settings = Pairwise { test: PairTest::Welch, ..Default::default() };
        let b = significance_brackets(&t, "y", "g", settings, BracketLabel::ExactP, 6).unwrap();
        let pairs: Vec<(&str, &str)> = b.iter().map(|b| (b.start.as_str(), b.end.as_str())).collect();
        assert_eq!(pairs, [("a", "b"), ("a", "c"), ("b", "c")]);
        let groups = vec![
            ("a".to_string(), vec![1.0, 1.2, 0.9, 1.1]),
            ("b".to_string(), vec![3.0, 3.2, 2.9, 3.1]),
            ("c".to_string(), vec![1.05, 1.15, 0.95, 1.0]),
        ];
        let expected = pairwise(&groups, settings).unwrap();
        for (bracket, (_, r)) in b.iter().zip(&expected) {
            assert_eq!(bracket.label, BracketLabel::ExactP.label(r.p_adjusted.unwrap()));
        }
    }
}
