//! How a colour looks with a colour-vision deficiency (a linear approximation per type).

/// Colour-vision deficiency simulation mode for the palette creator.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CvdMode {
    #[default]
    Normal,
    Deuteranopia,
    Protanopia,
    Tritanopia,
}

impl CvdMode {
    pub const ALL: [Self; 4] = [Self::Normal, Self::Deuteranopia, Self::Protanopia, Self::Tritanopia];

    pub fn label(self) -> &'static str {
        match self {
            Self::Normal => "Normal",
            Self::Deuteranopia => "Deuteranopia",
            Self::Protanopia => "Protanopia",
            Self::Tritanopia => "Tritanopia",
        }
    }
}

/// Simulates colour-vision deficiency on a `#RRGGBB` hex string.
pub fn simulate_cvd(hex: &str, mode: CvdMode) -> String {
    if mode == CvdMode::Normal {
        return hex.to_string();
    }
    let clean = hex.trim().trim_start_matches('#');
    if clean.len() != 6 {
        return hex.to_string();
    }
    let r = u8::from_str_radix(&clean[0..2], 16).unwrap_or(128) as f32;
    let g = u8::from_str_radix(&clean[2..4], 16).unwrap_or(128) as f32;
    let b = u8::from_str_radix(&clean[4..6], 16).unwrap_or(128) as f32;
    let m: [f32; 9] = match mode {
        CvdMode::Normal => [1., 0., 0., 0., 1., 0., 0., 0., 1.],
        CvdMode::Deuteranopia => [0.625, 0.375, 0., 0.7, 0.3, 0., 0., 0.3, 0.7],
        CvdMode::Protanopia => [0.567, 0.433, 0., 0.558, 0.442, 0., 0., 0.242, 0.758],
        CvdMode::Tritanopia => [0.95, 0.05, 0., 0., 0.433, 0.567, 0., 0.475, 0.525],
    };
    let clamp = |v: f32| v.round().clamp(0.0, 255.0) as u8;
    format!(
        "#{:02X}{:02X}{:02X}",
        clamp(r * m[0] + g * m[1] + b * m[2]),
        clamp(r * m[3] + g * m[4] + b * m[5]),
        clamp(r * m[6] + g * m[7] + b * m[8]),
    )
}
