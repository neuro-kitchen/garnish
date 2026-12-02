//! Gaussian kernel density estimates: what violins, density curves and ridgelines draw.
//!
//! The bandwidth is Silverman's rule of thumb (1986, eq. 3.31), `0.9 · min(sd, IQR / 1.34) ·
//! n^(−1/5)`, R's `bw.nrd0`, which `density()` and ggplot's `geom_density` use by default.

use garnish_ops::describe::quantile_sorted;

/// Silverman's bandwidth of `sorted` (ascending, finite); a small positive width when the values
/// do not spread.
pub fn silverman_bandwidth(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n < 2 {
        return 1.0;
    }
    let nf = n as f64;
    let mean = sorted.iter().sum::<f64>() / nf;
    let sd = (sorted.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (nf - 1.0)).sqrt();
    let iqr = quantile_sorted(sorted, 0.75) - quantile_sorted(sorted, 0.25);
    let spread = match (sd > 0.0, iqr > 0.0) {
        (true, true) => sd.min(iqr / 1.34),
        (true, false) => sd,
        (false, true) => iqr / 1.34,
        // R's fallbacks: |x₁|, then 1
        (false, false) => {
            if sorted[0] != 0.0 {
                sorted[0].abs()
            } else {
                1.0
            }
        }
    };
    0.9 * spread * nf.powf(-0.2)
}

/// The density of `sorted` (ascending, finite) at `points` evenly spaced values from `lo` to `hi`,
/// with bandwidth `bw`: `(x, density)` pairs whose density integrates to 1 over the line.
pub fn gaussian(sorted: &[f64], bw: f64, lo: f64, hi: f64, points: usize) -> Vec<(f64, f64)> {
    let points = points.max(2);
    let n = sorted.len().max(1) as f64;
    let norm = 1.0 / (n * bw * (2.0 * std::f64::consts::PI).sqrt());
    let step = (hi - lo) / (points - 1) as f64;
    (0..points)
        .map(|i| {
            let x = lo + i as f64 * step;
            let d: f64 = sorted.iter().map(|&v| (-0.5 * ((x - v) / bw).powi(2)).exp()).sum();
            (x, d * norm)
        })
        .collect()
}

/// The range a density is drawn over: the data's, widened by three bandwidths on each side (R's
/// `cut = 3`), so the tails reach zero.
pub fn support(sorted: &[f64], bw: f64) -> (f64, f64) {
    let (lo, hi) = (sorted[0], sorted[sorted.len() - 1]);
    (lo - 3.0 * bw, hi + 3.0 * bw)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bandwidth_matches_r_bw_nrd0() {
        // R: bw.nrd0(1:10) = 1.719286
        let x: Vec<f64> = (1..=10).map(f64::from).collect();
        assert!((silverman_bandwidth(&x) - 1.719_286).abs() < 1e-5);
    }

    #[test]
    fn density_integrates_to_one() {
        let x = [1.0, 2.0, 2.5, 3.0, 7.0];
        let bw = silverman_bandwidth(&x);
        let (lo, hi) = support(&x, bw);
        let d = gaussian(&x, bw, lo, hi, 512);
        let step = (hi - lo) / 511.0;
        let area: f64 = d.iter().map(|p| p.1).sum::<f64>() * step;
        assert!((area - 1.0).abs() < 0.01, "area {area}");
    }
}
