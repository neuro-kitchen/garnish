//! Multiple-comparison corrections: p-values adjusted for having tested several hypotheses at
//! once. Checked against statsmodels' `multipletests` (`bonferroni`, `holm`, `sidak`, `fdr_bh`).

use serde::{Deserialize, Serialize};

/// How to adjust p-values for several tests.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Correction {
    /// No adjustment.
    None,
    /// p · m: controls the family-wise error, conservative.
    Bonferroni,
    /// Holm's step-down: the family-wise error, uniformly more powerful than Bonferroni.
    #[default]
    Holm,
    /// 1 − (1 − p)^m: the family-wise error for independent tests.
    Sidak,
    /// Benjamini–Hochberg: the false discovery rate.
    BenjaminiHochberg,
}

/// `p_values` adjusted by `correction`, in the same order.
pub fn adjust(p_values: &[f64], correction: Correction) -> Vec<f64> {
    let m = p_values.len() as f64;
    let mut order: Vec<usize> = (0..p_values.len()).collect();
    order.sort_by(|&i, &j| p_values[i].total_cmp(&p_values[j]));
    let mut adjusted = vec![0.0; p_values.len()];
    match correction {
        Correction::None => adjusted.copy_from_slice(p_values),
        Correction::Bonferroni => {
            for (a, p) in adjusted.iter_mut().zip(p_values) {
                *a = (p * m).min(1.0);
            }
        }
        Correction::Sidak => {
            for (a, p) in adjusted.iter_mut().zip(p_values) {
                *a = 1.0 - (1.0 - p).powf(m);
            }
        }
        Correction::Holm => {
            // Smallest first: (m − rank) · p, never below the previous one
            let mut running = 0.0f64;
            for (rank, &i) in order.iter().enumerate() {
                running = running.max(((m - rank as f64) * p_values[i]).min(1.0));
                adjusted[i] = running;
            }
        }
        Correction::BenjaminiHochberg => {
            // Largest first: m / rank · p, never above the next one
            let mut running = 1.0f64;
            for (rank, &i) in order.iter().enumerate().rev() {
                running = running.min(m / (rank as f64 + 1.0) * p_values[i]);
                adjusted[i] = running.min(1.0);
            }
        }
    }
    adjusted
}
