use super::*;
use crate::linalg::symmetric_eigen_host;

/// Rows with a known spectrum: `L` rows of `D` features, variance decaying along random axes.
fn data(l: usize, d: usize, seed: u64) -> Vec<f32> {
    let mut rng = Normal(seed);
    let scales: Vec<f64> = (0..d).map(|i| 10.0 * 0.8f64.powi(i as i32) + 0.01).collect();
    // A random rotation would be costly; mixing two coordinates keeps the axes non-trivial
    (0..l)
        .flat_map(|_| {
            let z: Vec<f64> = scales.iter().map(|s| s * rng.next()).collect();
            (0..d).map(move |j| (z[j] + 0.5 * z[(j + 1) % d] + 3.0) as f32).collect::<Vec<_>>()
        })
        .collect()
}

/// Host covariance, its leading eigenvalues (device Jacobi on the host's `f64` matrix).
fn reference(client: &Client, x: &[f32], l: usize, d: usize, k: usize) -> Vec<f64> {
    let mean: Vec<f64> = (0..d).map(|j| (0..l).map(|i| x[i * d + j] as f64).sum::<f64>() / l as f64).collect();
    let mut c = vec![0.0f64; d * d];
    for i in 0..l {
        for a in 0..d {
            for b in 0..d {
                c[a * d + b] += (x[i * d + a] as f64 - mean[a]) * (x[i * d + b] as f64 - mean[b]);
            }
        }
    }
    c.iter_mut().for_each(|v| *v /= (l - 1) as f64);
    symmetric_eigen_host::<f32>(client, &c, d, EigenOptions::default()).values[..k].to_vec()
}

fn check(client: &Client, opts: TopComponentsOptions, iterate: bool) {
    let (l, d, k) = (3000usize, 64usize, 5usize);
    let x = data(l, d, 1);
    let src = HostRows { data: &x, dim: d };
    let fit = TopComponents::fit(client, &src, k, &opts);
    assert_eq!(fit.iterations > 0, iterate, "{opts:?}");
    let want = reference(client, &x, l, d, k);
    for (g, w) in fit.variances.iter().zip(&want) {
        assert!((g - w).abs() < 2e-3 * w, "variances {:?} vs {want:?}", fit.variances);
    }
    // Orthonormal components, features with those variances
    for a in 0..k {
        for b in 0..k {
            let dot: f32 = (0..d).map(|t| fit.components[a * d + t] * fit.components[b * d + t]).sum();
            assert!((dot - if a == b { 1.0 } else { 0.0 }).abs() < 1e-3, "<{a},{b}> = {dot}");
        }
    }
    let f = fit.transform(client, &src, 1 << 12);
    assert_eq!(f.len(), l * k);
    let var0 = (0..l).map(|i| (f[i * k] as f64).powi(2)).sum::<f64>() / (l - 1) as f64;
    assert!((var0 - want[0]).abs() < 2e-3 * want[0], "{var0} vs {}", want[0]);
}

fn all_paths(client: &Client) {
    // Small batches: the sums run over many batches
    let base = TopComponentsOptions { batch_elements: 64 * 100, ..Default::default() };
    // Direct (k + oversamples ≥ D / 2)
    check(client, TopComponentsOptions { oversamples: 30, ..base }, false);
    // Exact subspace iteration (oversamples small against D)
    check(client, TopComponentsOptions { oversamples: 3, ..base }, true);
    // Implicit ("randomized"), more iterations than scikit-learn's to reach the test tolerance
    check(client, TopComponentsOptions { exact_cap: 10, oversamples: 10, randomized_iterations: Some(12), ..base }, true);
}
runtime_test!(test_top_components_match_the_covariance, all_paths);

/// Fewer rows than features: the Gram-matrix path gives the covariance's leading variances and
/// orthonormal components, without iterating, with `k` close to `L`.
fn dual_path(client: &Client) {
    let (l, d, k) = (120usize, 300usize, 100usize);
    let x = data(l, d, 2);
    let src = HostRows { data: &x, dim: d };
    let opts = TopComponentsOptions { dual_max_rows: 4096, ..Default::default() };
    let fit = TopComponents::fit(client, &src, k, &opts);
    assert_eq!((fit.iterations, fit.k), (0, k));
    let want = reference(client, &x, l, d, 10);
    for (g, w) in fit.variances.iter().zip(&want) {
        assert!((g - w).abs() < 2e-3 * w, "variances {:?} vs {want:?}", &fit.variances[..10]);
    }
    for a in 0..10 {
        for b in 0..10 {
            let dot: f32 = (0..d).map(|t| fit.components[a * d + t] * fit.components[b * d + t]).sum();
            assert!((dot - if a == b { 1.0 } else { 0.0 }).abs() < 1e-3, "<{a},{b}> = {dot}");
        }
    }
}
runtime_test!(test_top_components_dual_path, dual_path);
