#![allow(dead_code)]

/// A deterministic test signal of `n` values: smooth parts, steps and a little pseudo-noise, so
/// kernels meet negative values, zero crossings and a wide range.
pub fn signal(n: usize) -> Vec<f32> {
    (0..n).map(|i| (i as f32 * 0.37).sin() * 50.0 + ((i * 7919) % 101) as f32 - 50.0).collect()
}

/// Largest absolute difference.
pub fn max_err(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len(), "lengths differ");
    a.iter().zip(b).fold(0.0f32, |m, (x, y)| m.max((x - y).abs()))
}
