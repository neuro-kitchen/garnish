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
/// Nature Publishing Group (NPG) inspired colorblind-safe palette.
const NPG: [&str; 7] = ["#E64B35", "#4DBBD5", "#00A087", "#3C5488", "#F39B7F", "#8491B4", "#91D1C2"];
/// AAAS / Science inspired palette.
const AAAS: [&str; 7] = ["#3B4992", "#EE0000", "#008B45", "#631879", "#008280", "#BB0021", "#5F559B"];

const FONTS: &str = "Inter, \"Helvetica Neue\", Helvetica, Arial, sans-serif";
const PUB_FONTS: &str = "Helvetica, Arial, \"Liberation Sans\", sans-serif";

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
            ThemeName::Nature => Self {
                background: "#ffffff",
                text: "#000000",
                muted: "#222222",
                axis: "#000000",
                grid: "#f2f2f2",
                palette: &NPG,
                font_family: PUB_FONTS,
                font_size: 9.0,
                title_size: 11.0,
                point_radius: 2.4,
                line_width: 1.1,
            },
            ThemeName::Science => Self {
                background: "#ffffff",
                text: "#000000",
                muted: "#222222",
                axis: "#000000",
                grid: "#f4f4f4",
                palette: &AAAS,
                font_family: PUB_FONTS,
                font_size: 9.5,
                title_size: 11.5,
                point_radius: 2.5,
                line_width: 1.2,
            },
            ThemeName::Cell => Self {
                background: "#ffffff",
                text: "#111111",
                muted: "#333333",
                axis: "#111111",
                grid: "#efefef",
                palette: &OKABE_ITO,
                font_family: PUB_FONTS,
                font_size: 10.0,
                title_size: 12.0,
                point_radius: 2.8,
                line_width: 1.3,
            },
            ThemeName::Minimal => Self {
                background: "#ffffff",
                text: "#1f2328",
                muted: "#656d76",
                axis: "#d0d7de",
                grid: "#f6f8fa",
                palette: &OKABE_ITO,
                font_family: FONTS,
                font_size: 11.0,
                title_size: 13.5,
                point_radius: 2.8,
                line_width: 1.4,
            },
        }
    }

    /// The colour of level `index`.
    pub fn color(&self, index: usize) -> &'static str {
        self.palette[index % self.palette.len()]
    }
}
