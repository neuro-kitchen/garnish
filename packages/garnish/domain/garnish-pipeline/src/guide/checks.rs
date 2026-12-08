//! The assumption checks shown with a result: normality, equal spread and sample size, in words.

use garnish_core::Table;

/// One live data assumption check displayed at the top of the Results panel.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct DataCheckItem {
    pub name: String,
    pub value: String,
    pub note: String,
    pub pass: bool,
}

/// Runs [`super::assess`] on `(table, y, by)` and formats human-readable checks.
pub fn compute_data_checks(table: &Table, y: &str, by: Option<&str>) -> Vec<DataCheckItem> {
    let by_slice: Vec<&str> = by.into_iter().collect();
    let a = super::assess(table, y, &by_slice);
    let mut out = Vec::new();

    // 1. Normality (Shapiro-Wilk)
    let norm_vals: Vec<String> = a
        .normality
        .iter()
        .map(|(grp, p)| match p {
            Some(pv) if *pv < 0.001 => format!("{grp}: p < .001"),
            Some(pv) => format!("{grp}: p = {pv:.2}"),
            None => format!("{grp}: n/a"),
        })
        .collect();
    let norm_ok = a.normal_enough();
    out.push(DataCheckItem {
        name: "Normality (Shapiro–Wilk)".into(),
        value: if norm_vals.is_empty() { "Not computed".into() } else { norm_vals.join(" · ") },
        note: if norm_ok {
            "Consistent with normal distribution (or n ≥ 30 per group)".into()
        } else {
            "Deviates from normality → consider Kruskal–Wallis or Mann–Whitney".into()
        },
        pass: norm_ok,
    });

    // 2. Equal spread (SD ratio)
    if let Some(ratio) = a.spread_ratio {
        let eq = a.equal_spread();
        out.push(DataCheckItem {
            name: "Equal spread (SD ratio)".into(),
            value: format!("{ratio:.2}× (largest SD / smallest SD)"),
            note: if eq {
                "Within 1.5× threshold — standard ANOVA or Welch valid".into()
            } else {
                "Exceeds 1.5× → Welch's ANOVA / Welch t recommended".into()
            },
            pass: eq,
        });
    }

    // 3. Sample size
    out.push(DataCheckItem {
        name: "Sample size".into(),
        value: format!("{} rows total (smallest group n = {})", table.height(), a.min_n),
        note: if a.min_n >= 10 {
            "Adequate sample size per group".into()
        } else {
            "Small group size — prefer exact or non-parametric tests".into()
        },
        pass: a.min_n >= 10,
    });
    out
}
