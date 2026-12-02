//! What a run draws: the epoch's shuffle, distinct starting points, the splits that revive clusters.

use super::Rng;

/// Relative coordinate offset of a split's donor and child.
const SPLIT_EPSILON: f64 = 1e-4;

/// Dead clusters to revive and their donors, from the masses: the clusters below `τ · mean mass`
/// take the place of donors drawn without replacement ∝ mass (Gumbel keys on one uniform per
/// cluster, all drawn as the reference does). Pairs `(donor, revived)`.
pub(super) fn plan_splits(mass: &[f64], tau: f64, rng: &mut Rng) -> Vec<(usize, usize)> {
    let k = mass.len();
    if tau <= 0.0 {
        return Vec::new();
    }
    let threshold = tau * mass.iter().sum::<f64>() / k as f64;
    let unused: Vec<usize> = (0..k).filter(|&c| mass[c] < threshold).collect();
    let uniform: Vec<f64> = (0..k).map(|_| rng.uniform().max(f64::MIN_POSITIVE)).collect();
    let mut donors: Vec<(f64, usize)> = (0..k).filter(|&c| mass[c] >= threshold && mass[c] > 0.0).map(|c| (mass[c].ln() - (-uniform[c].ln()).ln(), c)).collect();
    donors.sort_by(|a, b| b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)));
    donors.into_iter().map(|(_, c)| c).zip(unused).collect()
}

/// Splits each donor of `pairs` with its revived cluster: the two share the donor's mass and sit
/// at `c ⊙ (1 ∓ 10⁻⁴ s)`, `s = (+1, −1, …)`; a zero donor moves the child's first coordinate by one
/// `f32` step so the two differ. `centres` is `[k, d]`.
pub(super) fn apply_splits(centres: &mut [f64], mass: &mut [f64], d: usize, pairs: &[(usize, usize)]) {
    for &(source, target) in pairs {
        let half = mass[source] / 2.0;
        for f in 0..d {
            let s = if f % 2 == 0 { 1.0 } else { -1.0 };
            let c = centres[source * d + f];
            centres[source * d + f] = c * (1.0 - SPLIT_EPSILON * s);
            centres[target * d + f] = c * (1.0 + SPLIT_EPSILON * s);
        }
        if d > 0 && (0..d).all(|f| centres[source * d + f] == centres[target * d + f]) {
            let v = centres[target * d] as f32;
            centres[target * d] = f32::from_bits(if v >= 0.0 { v.to_bits() + 1 } else { v.to_bits() - 1 }) as f64;
        }
        mass[source] = half;
        mass[target] = half;
    }
}

/// The epoch's shuffle: a Feistel network on `2 · half` bits with four round keys.
#[derive(Clone, Copy)]
pub(super) struct Shuffle {
    pub(super) half: u32,
    pub(super) mask: u32,
    pub(super) keys: [u32; 4],
}

impl Shuffle {
    /// The shuffle of `0..n` for one epoch (four keys from `rng`).
    pub(super) fn new(n: usize, rng: &mut Rng) -> Self {
        let bits = usize::BITS - (n.max(4) - 1).leading_zeros();
        let half = bits.div_ceil(2);
        let keys = [rng.next_u64() as u32, rng.next_u64() as u32, rng.next_u64() as u32, rng.next_u64() as u32];
        Self { half, mask: (1u32 << half) - 1, keys }
    }

    /// Position `j` of the shuffle of `0..n` (the kernels' `shuffle_index`, bit for bit).
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn index(&self, j: u32, n: u32) -> u32 {
        let mix = |x: u32, key: u32| {
            let mut h = x ^ key;
            h = h.wrapping_mul(0x9E37_79B1);
            h ^= h >> 15;
            h = h.wrapping_mul(0x85EB_CA6B);
            h ^ (h >> 13)
        };
        let mut x = j;
        loop {
            let (mut l, mut r) = (x >> self.half, x & self.mask);
            for key in self.keys {
                let t = l ^ (mix(r, key) & self.mask);
                l = r;
                r = t;
            }
            x = (l << self.half) | r;
            if x < n {
                return x;
            }
        }
    }
}

/// `k` distinct indices of `0..n`, drawn from `rng` (a partial Fisher-Yates).
pub(super) fn sample_distinct(n: usize, k: usize, rng: &mut Rng) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..n).collect();
    for i in 0..k {
        let j = i + (rng.next_u64() % (n - i) as u64) as usize;
        idx.swap(i, j);
    }
    idx.truncate(k);
    idx
}
