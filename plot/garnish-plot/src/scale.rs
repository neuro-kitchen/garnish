//! Position scales: data values to pixels.
//!
//! - [`Continuous`]: linear or log10; the data's range widened by 5 % on each side (ggplot's
//!   expansion) unless limits are given; zero included when bars or counts start there.
//! - [`Discrete`]: groups to bands of equal width, in the order the groups first appear.
//!
//! Ticks are "nice numbers" (Heckbert, Graphics Gems 1990): steps of 1, 2 or 5 times a power of
//! ten, labelled with the decimals the step needs and no more.

use crate::spec::{ScaleSpec, Transform};

/// A continuous position scale.
#[derive(Debug, Clone, PartialEq)]
pub struct Continuous {
    /// The data range shown (transformed units for log scales: log10 of the data).
    pub domain: (f64, f64),
    /// The pixels it spans (for y, from bottom to top: the first is the larger).
    pub range: (f64, f64),
    pub transform: Transform,
}

impl Continuous {
    /// The scale for `values` (non-finite ones and, on a log scale, non-positive ones left out).
    pub fn new(values: impl IntoIterator<Item = f64>, spec: &ScaleSpec, include_zero: bool, range: (f64, f64)) -> Self {
        let forward = |v: f64| match spec.transform {
            Transform::Linear => v,
            Transform::Log10 => v.log10(),
        };
        let domain = match spec.limits {
            Some((lo, hi)) => (forward(lo), forward(hi)),
            None => {
                let mut lo = f64::INFINITY;
                let mut hi = f64::NEG_INFINITY;
                for v in values.into_iter().map(forward).filter(|v| v.is_finite()) {
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
                if include_zero && spec.transform == Transform::Linear {
                    lo = lo.min(0.0);
                    hi = hi.max(0.0);
                }
                if !lo.is_finite() {
                    (0.0, 1.0)
                } else if lo == hi {
                    (lo - 0.5, hi + 0.5)
                } else {
                    // Widen by 5 % each side, except where zero is the start of bars
                    let pad = 0.05 * (hi - lo);
                    let lo = if include_zero && lo == 0.0 { lo } else { lo - pad };
                    let hi = if include_zero && hi == 0.0 { hi } else { hi + pad };
                    (lo, hi)
                }
            }
        };
        Self { domain, range, transform: spec.transform }
    }

    /// The pixel of data value `v`.
    pub fn map(&self, v: f64) -> f64 {
        let t = match self.transform {
            Transform::Linear => v,
            Transform::Log10 => v.log10(),
        };
        let (d0, d1) = self.domain;
        let (r0, r1) = self.range;
        r0 + (t - d0) / (d1 - d0) * (r1 - r0)
    }

    /// The ticks within the domain: (data value, label).
    pub fn ticks(&self, target: usize) -> Vec<(f64, String)> {
        match self.transform {
            Transform::Linear => nice_ticks(self.domain.0, self.domain.1, target),
            Transform::Log10 => {
                let (lo, hi) = (self.domain.0.ceil() as i32, self.domain.1.floor() as i32);
                (lo..=hi)
                    .map(|k| (10f64.powi(k), format_number(10f64.powi(k), k.min(0).unsigned_abs() as usize)))
                    .collect()
            }
        }
    }
}

/// A discrete position scale: one band per level.
#[derive(Debug, Clone, PartialEq)]
pub struct Discrete {
    pub levels: Vec<String>,
    pub range: (f64, f64),
}

impl Discrete {
    /// The band width in pixels.
    pub fn band(&self) -> f64 {
        (self.range.1 - self.range.0).abs() / self.levels.len().max(1) as f64
    }

    /// The pixel at the centre of level `index`'s band.
    pub fn center(&self, index: usize) -> f64 {
        let sign = if self.range.1 >= self.range.0 { 1.0 } else { -1.0 };
        self.range.0 + sign * self.band() * (index as f64 + 0.5)
    }

    pub fn index(&self, level: &str) -> Option<usize> {
        self.levels.iter().position(|l| l == level)
    }
}

/// 1, 2, 5 or 10 times a power of ten, near `x` (rounded, or the next above).
fn nice(x: f64, round: bool) -> f64 {
    let exponent = x.log10().floor();
    let fraction = x / 10f64.powf(exponent);
    let nice = if round {
        match fraction {
            f if f < 1.5 => 1.0,
            f if f < 3.0 => 2.0,
            f if f < 7.0 => 5.0,
            _ => 10.0,
        }
    } else {
        match fraction {
            f if f <= 1.0 => 1.0,
            f if f <= 2.0 => 2.0,
            f if f <= 5.0 => 5.0,
            _ => 10.0,
        }
    };
    nice * 10f64.powf(exponent)
}

/// About `target` ticks of a nice step within [lo, hi], labelled with the step's decimals.
pub fn nice_ticks(lo: f64, hi: f64, target: usize) -> Vec<(f64, String)> {
    if !(hi > lo) {
        return vec![(lo, format_number(lo, 2))];
    }
    let step = nice(nice(hi - lo, false) / (target.max(2) - 1) as f64, true);
    let decimals = (-step.log10().floor()).max(0.0) as usize;
    let first = (lo / step).ceil();
    let last = (hi / step).floor();
    ((first as i64)..=(last as i64))
        .map(|k| {
            let v = k as f64 * step;
            // −0 written as 0
            let v = if v == 0.0 { 0.0 } else { v };
            (v, format_number(v, decimals))
        })
        .collect()
}

/// `v` with `decimals` digits after the point; a minus sign, not a hyphen.
pub fn format_number(v: f64, decimals: usize) -> String {
    format!("{v:.decimals$}").replace('-', "−")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nice_steps_and_labels() {
        let labels: Vec<String> = nice_ticks(0.0, 9.3, 5).into_iter().map(|t| t.1).collect();
        assert_eq!(labels, ["0", "2", "4", "6", "8"]);
        let labels: Vec<String> = nice_ticks(-0.13, 0.42, 5).into_iter().map(|t| t.1).collect();
        assert_eq!(labels, ["0.0", "0.2", "0.4"], "a step of 0.2: about five ticks over 0.55");
    }

    #[test]
    fn scales_map_and_include_zero() {
        let spec = ScaleSpec::default();
        let y = Continuous::new([2.0, 10.0], &spec, true, (400.0, 0.0));
        assert_eq!(y.domain.0, 0.0, "bars start at zero, unpadded");
        assert_eq!(y.map(0.0), 400.0);
        let log = Continuous::new(
            [1.0, 1000.0],
            &ScaleSpec { transform: Transform::Log10, limits: None },
            false,
            (0.0, 300.0),
        );
        assert_eq!(log.ticks(5).iter().map(|t| t.1.as_str()).collect::<Vec<_>>(), ["1", "10", "100", "1000"]);
        let x = Discrete { levels: vec!["a".into(), "b".into()], range: (0.0, 200.0) };
        assert_eq!((x.band(), x.center(1)), (100.0, 150.0));
    }
}
