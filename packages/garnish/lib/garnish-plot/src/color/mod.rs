//! Colour science for palettes: how far apart two colours look (CIE L*a*b*, ΔE), how a palette
//! reads with colour-vision deficiencies, and colour harmonies for making one.
//!
//! | File | What |
//! |---|---|
//! | [`lab`] | sRGB, relative luminance, CIE L*a*b*, ΔE (CIE76) |
//! | [`cvd`] | colour-vision deficiency simulation |
//! | [`harmony`] | harmony rules and palettes from a hue |

pub mod cvd;
pub mod harmony;
pub mod lab;

pub use cvd::{CvdMode, simulate_cvd};
pub use harmony::{HarmonyRule, generate_harmony, hsl_to_hex};
pub use lab::{delta_e, hex_lab, hex_rgb, min_delta_e, relative_luminance};
