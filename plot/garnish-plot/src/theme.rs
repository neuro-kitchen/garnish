//! How figures look: garnish's own style, quiet so the data speaks. Light and dark, the same
//! layout; the categorical colours are Okabe & Ito's (2008), distinguishable with every common
//! form of colour blindness and the palette journals recommend.

use crate::spec::ThemeName;

/// Colours, type and mark sizes.
#[derive(Debug, Clone, PartialEq)]
pub struct Theme {
    pub background: &'static str,
    pub text: &'static str,
    /// Tick labels, axis titles.
    pub muted: &'static str,
    pub axis: &'static str,
    pub grid: &'static str,
    /// Categorical colours, in order.
    pub palette: &'static [&'static str],
    pub font_family: &'static str,
    /// Tick labels and legend (px).
    pub font_size: f64,
    pub title_size: f64,
    pub point_radius: f64,
    pub line_width: f64,
}

/// Okabe–Ito, without its black (the text colour) and with its yellow last (low contrast on white).
const OKABE_ITO: [&str; 7] = ["#0072B2", "#E69F00", "#009E73", "#CC79A7", "#56B4E9", "#D55E00", "#F0E442"];

const FONTS: &str = "Inter, \"Helvetica Neue\", Helvetica, Arial, sans-serif";

impl Theme {
    pub fn named(name: ThemeName) -> Self {
        match name {
            ThemeName::Light => Self {
                background: "#ffffff",
                text: "#1f2328",
                muted: "#57606a",
                axis: "#8c959f",
                grid: "#eaeef2",
                palette: &OKABE_ITO,
                font_family: FONTS,
                font_size: 12.0,
                title_size: 15.0,
                point_radius: 3.2,
                line_width: 1.6,
            },
            ThemeName::Dark => Self {
                background: "#0d1117",
                text: "#e6edf3",
                muted: "#9da7b1",
                axis: "#6e7681",
                grid: "#21262d",
                palette: &OKABE_ITO,
                font_family: FONTS,
                font_size: 12.0,
                title_size: 15.0,
                point_radius: 3.2,
                line_width: 1.6,
            },
        }
    }

    /// The colour of level `index`.
    pub fn color(&self, index: usize) -> &'static str {
        self.palette[index % self.palette.len()]
    }
}
