//! sRGB colours, their luminance, CIE L*a*b* (D65) and the CIE76 colour difference.

/// A colour's relative luminance (0 black … 1 white).
pub fn relative_luminance(hex: &str) -> f64 {
    let (r, g, b) = hex_rgb(hex);
    let lin = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// `#rrggbb` as 0..1 channels.
pub fn hex_rgb(hex: &str) -> (f64, f64, f64) {
    let v = u32::from_str_radix(hex.trim().trim_start_matches('#'), 16).unwrap_or(0x888888);
    (((v >> 16) & 255) as f64 / 255.0, ((v >> 8) & 255) as f64 / 255.0, (v & 255) as f64 / 255.0)
}

/// A colour in CIE L*a*b* (D65).
pub fn hex_lab(hex: &str) -> (f64, f64, f64) {
    let (r, g, b) = hex_rgb(hex);
    let lin = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (lin(r), lin(g), lin(b));
    let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
    let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
    let f = |t: f64| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 };
    let (fx, fy, fz) = (f(x), f(y), f(z));
    (116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz))
}

/// The CIE76 colour difference ΔE between two colours (about 2.3: just noticeable; 10+: clearly
/// different; 20+: distinct at a glance).
pub fn delta_e(a: &str, b: &str) -> f64 {
    let (l1, a1, b1) = hex_lab(a);
    let (l2, a2, b2) = hex_lab(b);
    ((l1 - l2).powi(2) + (a1 - a2).powi(2) + (b1 - b2).powi(2)).sqrt()
}

/// The smallest ΔE between any two of `colors`, and the pair (indices).
pub fn min_delta_e(colors: &[String]) -> Option<(f64, usize, usize)> {
    let mut best: Option<(f64, usize, usize)> = None;
    for i in 0..colors.len() {
        for j in i + 1..colors.len() {
            let d = delta_e(&colors[i], &colors[j]);
            if best.is_none_or(|b| d < b.0) {
                best = Some((d, i, j));
            }
        }
    }
    best
}
