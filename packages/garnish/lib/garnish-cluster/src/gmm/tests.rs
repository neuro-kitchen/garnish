use super::*;

#[test]
fn test_gmm_bic_selects_three_clusters_and_recovers_labels() {
    let centers = [[-8.0f32, -6.0], [0.0, 7.0], [9.0, -4.0]];
    let n_per = 60;
    let n = 3 * n_per;
    let d = 2;
    let mut features = Vec::with_capacity(n * d);

    let mut state = 0x1357_9BDFu64;
    let mut next_norm = || -> f32 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let u1 = ((state >> 32) as f32 / (u32::MAX as f32)).clamp(1e-6, 1.0 - 1e-6);
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
        let u2 = (state >> 32) as f32 / (u32::MAX as f32);
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f32::consts::PI * u2).cos()
    };

    for c in 0..3 {
        for _ in 0..n_per {
            features.push(centers[c][0] + 0.6 * next_norm());
            features.push(centers[c][1] + 0.6 * next_norm());
        }
    }

    struct Task<'a>(&'a [f32], usize, usize);
    impl garnish_core::compute::ComputeTask for Task<'_> {
        type Output = GmmResult;
        fn run(self, client: Client) -> GmmResult {
            cluster_gmm_bic(&client, self.0, self.1, self.2, 1, 6)
        }
    }
    let targets = garnish_core::compute::ComputeTarget::for_tests();
    assert!(!targets.is_empty(), "no CubeCL runtime compiled in");
    for target in targets {
    let res = target.run(Task(&features, n, d)).expect("runtime");
    assert_eq!(res.num_clusters, 3, "BIC selected K={}", res.num_clusters);

    let l0 = res.labels[0];
    let l1 = res.labels[n_per];
    let l2 = res.labels[2 * n_per];
    assert_ne!(l0, l1);
    assert_ne!(l1, l2);
    assert_ne!(l0, l2);

    let mut correct = 0usize;
    for i in 0..n_per {
        if res.labels[i] == l0 {
            correct += 1;
        }
        if res.labels[n_per + i] == l1 {
            correct += 1;
        }
        if res.labels[2 * n_per + i] == l2 {
            correct += 1;
        }
    }
    assert!(correct as f32 / (n as f32) > 0.98);
    }
}
