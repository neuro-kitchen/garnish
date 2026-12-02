//! Precision and log-determinant of a covariance.

use garnish_linalg::linalg::spd_inverse_logdet;

/// Precision and `ln det` of a diagonal covariance (each variance at least `reg`).
pub(super) fn diagonal_inverse_logdet(cov: &[f32], d: usize, reg: f32) -> (Vec<f32>, f64) {
    let mut inv = vec![0.0f32; d * d];
    let mut log_det = 0.0f64;
    for f in 0..d {
        let v = cov[f * d + f].max(reg);
        inv[f * d + f] = 1.0 / v;
        log_det += (v as f64).ln();
    }
    (inv, log_det)
}

/// Times the diagonal jitter grows (×10 each, from `reg`) before giving up on a covariance that
/// is not positive definite.
const CHOLESKY_JITTER_ATTEMPTS: usize = 6;

/// Precision matrix and `ln det` of covariance `cov` (`[d, d]`) by Cholesky (exact). A covariance
/// that is not positive definite gets `reg`, `10·reg`, … added to its diagonal until it is; if
/// none works, the diagonal alone (each variance at least `reg`) is used.
pub(super) fn invert_spd_and_logdet(cov: &[f32], d: usize, reg: f32) -> (Vec<f32>, f64) {
    let mut a: Vec<f64> = cov.iter().map(|&v| v as f64).collect();
    let mut jitter = 0.0f64;
    for attempt in 0..=CHOLESKY_JITTER_ATTEMPTS {
        if let Some((inv, log_det)) = spd_inverse_logdet(&a, d) {
            return (inv.into_iter().map(|v| v as f32).collect(), log_det);
        }
        let next = reg as f64 * 10f64.powi(attempt as i32);
        for f in 0..d {
            a[f * d + f] += next - jitter;
        }
        jitter = next;
    }
    let mut inv = vec![0.0f32; d * d];
    let mut log_det = 0.0f64;
    for f in 0..d {
        let v = cov[f * d + f].max(reg);
        inv[f * d + f] = 1.0 / v;
        log_det += (v as f64).ln();
    }
    (inv, log_det)
}
