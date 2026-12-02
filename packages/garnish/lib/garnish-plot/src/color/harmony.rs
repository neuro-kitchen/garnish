//! Colour harmonies: palettes from one hue by a rule (triad, analogous, …).

use std::collections::BTreeMap;

/// Harmony rules of the palette creator's colour wheel.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum HarmonyRule {
    #[default]
    Triad,
    Analogous,
    Complementary,
    Split,
    Square,
    Custom,
}

impl HarmonyRule {
    pub const ALL: [Self; 6] = [
        Self::Triad,
        Self::Analogous,
        Self::Complementary,
        Self::Split,
        Self::Square,
        Self::Custom,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Triad => "Triad",
            Self::Analogous => "Analogous",
            Self::Complementary => "Compl.",
            Self::Split => "Split",
            Self::Square => "Square",
            Self::Custom => "Custom",
        }
    }

    pub fn offsets(self) -> &'static [f32] {
        match self {
            Self::Triad => &[0.0, 120.0, 240.0, 60.0, 180.0, 300.0, 30.0],
            Self::Analogous => &[0.0, 28.0, -28.0, 56.0, -56.0, 84.0, -84.0],
            Self::Complementary => &[0.0, 180.0, 20.0, 200.0, -20.0, 160.0, 40.0],
            Self::Split => &[0.0, 150.0, 210.0, 30.0, 180.0, 330.0, 90.0],
            Self::Square => &[0.0, 90.0, 180.0, 270.0, 45.0, 135.0, 225.0],
            Self::Custom => &[0.0, 42.0, 135.0, 222.0, 295.0, 180.0, 88.0],
        }
    }
}

/// Converts HSL (`h` in 0..360, `s`/`l` in 0..100) to `#RRGGBB`.
pub fn hsl_to_hex(h: f32, s: f32, l: f32) -> String {
    let s = (s / 100.0).clamp(0.0, 1.0);
    let l = (l / 100.0).clamp(0.0, 1.0);
    let a = s * l.min(1.0 - l);
    let f = |n: f32| -> u8 {
        let k = (n + h / 30.0) % 12.0;
        let v = l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0);
        (v * 255.0).round().clamp(0.0, 255.0) as u8
    };
    format!("#{:02X}{:02X}{:02X}", f(0.0), f(8.0), f(4.0))
}

/// Generates `count` colours from base hue, harmony rule, saturation, lightness, and locked overrides.
pub fn generate_harmony(
    hue: f32,
    rule: HarmonyRule,
    count: usize,
    sat: f32,
    lit: f32,
    locked: &BTreeMap<usize, String>,
) -> Vec<String> {
    rule.offsets()
        .iter()
        .take(count.clamp(2, 7))
        .enumerate()
        .map(|(i, &off)| {
            if let Some(hex) = locked.get(&i) {
                return hex.clone();
            }
            let h = (hue + off).rem_euclid(360.0);
            let l = (lit + if i % 2 == 0 { 0.0 } else { 5.0 }).clamp(22.0, 78.0);
            hsl_to_hex(h, sat, l)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{CvdMode, simulate_cvd};

    #[test]
    fn harmony_and_cvd_produce_valid_hex() {
        let cols = generate_harmony(24.0, HarmonyRule::Triad, 5, 72.0, 50.0, &BTreeMap::new());
        assert_eq!(cols.len(), 5);
        for c in &cols {
            assert!(c.starts_with('#') && c.len() == 7);
            let sim = simulate_cvd(c, CvdMode::Deuteranopia);
            assert!(sim.starts_with('#') && sim.len() == 7);
        }
    }
}
