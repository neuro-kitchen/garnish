//! Views for display: a screen shows a few thousand pixels of data that may hold billions of values,
//! so each pixel column shows the min and max of the values it covers (an envelope). A [`Pyramid`]
//! keeps envelopes at power-of-two bins, so any zoom reads the nearest level instead of the data.
//!
//! Host side, on `f32` rows; the device version (folded into the last pipeline ops, as
//! dsp-kitchen's view does) comes with the first view that needs it.

use serde::{Deserialize, Serialize};

/// The min and max of the values one bin covers.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MinMax {
    pub min: f32,
    pub max: f32,
}

impl MinMax {
    const EMPTY: MinMax = MinMax { min: f32::INFINITY, max: f32::NEG_INFINITY };

    fn add(self, other: MinMax) -> MinMax {
        MinMax { min: self.min.min(other.min), max: self.max.max(other.max) }
    }
}

/// The envelope of `values` with `bin` values per entry (the last entry may cover fewer). NaNs
/// are skipped; a bin of NaNs only is `EMPTY` (min > max: draw nothing).
pub fn envelope(values: &[f32], bin: usize) -> Vec<MinMax> {
    let bin = bin.max(1);
    values
        .chunks(bin)
        .map(|chunk| {
            chunk.iter().filter(|v| !v.is_nan()).fold(MinMax::EMPTY, |acc, &v| acc.add(MinMax { min: v, max: v }))
        })
        .collect()
}

/// Envelopes of one row at bins `base`, `2 · base`, `4 · base`, … until one entry is left.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pyramid {
    pub base: usize,
    pub levels: Vec<Vec<MinMax>>,
}

impl Pyramid {
    pub fn build(values: &[f32], base: usize) -> Self {
        let base = base.max(1);
        let mut levels = vec![envelope(values, base)];
        while levels.last().is_some_and(|l| l.len() > 1) {
            let next = levels
                .last()
                .unwrap()
                .chunks(2)
                .map(|pair| pair.iter().fold(MinMax::EMPTY, |a, &b| a.add(b)))
                .collect();
            levels.push(next);
        }
        Self { base, levels }
    }

    /// The coarsest level whose bins are at most `values_per_pixel` values wide (level 0 when even
    /// that is wider), and its bin width.
    pub fn level_for(&self, values_per_pixel: usize) -> (usize, &[MinMax]) {
        let mut level = 0;
        while level + 1 < self.levels.len() && self.base << (level + 1) <= values_per_pixel {
            level += 1;
        }
        (self.base << level, &self.levels[level])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_agree_with_direct_envelopes() {
        let values: Vec<f32> = (0..1000).map(|i| ((i * 37) % 101) as f32 - 50.0).collect();
        let pyramid = Pyramid::build(&values, 4);
        for (level, entries) in pyramid.levels.iter().enumerate() {
            assert_eq!(entries, &envelope(&values, 4 << level), "level {level}");
        }
        assert_eq!(pyramid.levels.last().unwrap().len(), 1);
        assert_eq!(pyramid.level_for(3).0, 4, "finer than the base: the base");
        assert_eq!(pyramid.level_for(20).0, 16);
    }

    #[test]
    fn nans_are_skipped() {
        let e = envelope(&[1.0, f32::NAN, -2.0, f32::NAN], 2);
        assert_eq!(e[0], MinMax { min: 1.0, max: 1.0 });
        assert_eq!(e[1], MinMax { min: -2.0, max: -2.0 });
    }
}
