//! Named palettes: built in (Okabe–Ito first, for colour-blind readers), and those a person
//! saved in `.garnish/palettes/<name>.json`.

use std::path::Path;

use lienzo::color::relative_luminance;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Colour palette category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PaletteKind {
    Categorical,
    Sequential,
    Diverging,
    Custom,
}

impl PaletteKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Categorical => "Categorical",
            Self::Sequential => "Sequential",
            Self::Diverging => "Diverging",
            Self::Custom => "Custom",
        }
    }
}

/// A named colour palette (built-in or saved in `.garnish/palettes/*.json`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PaletteSpec {
    pub name: String,
    pub kind: PaletteKind,
    pub colors: Vec<String>,
    /// The plots' background with this palette (`#rrggbb`); none: the theme's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
}

impl PaletteSpec {
    /// Applies the palette's background to a plot style that sets none (with text that reads on it).
    pub fn apply_background(&self, style: &mut lienzo::PlotStyle) {
        if style.background.is_none()
            && let Some(bg) = &self.background
        {
            style.background = Some(bg.clone());
            if style.foreground.is_none() {
                style.foreground = Some(if relative_luminance(bg) < 0.3 { "#e8eaed".into() } else { "#222222".into() });
            }
        }
    }
}

/// Built-in publication palettes (Okabe–Ito default for colour-blind accessibility).
pub fn builtin_palettes() -> Vec<PaletteSpec> {
    vec![
        PaletteSpec {
            name: "Okabe-Ito".into(),
            kind: PaletteKind::Categorical,
            background: None,
            colors: vec![
                "#0072b2".into(),
                "#e69f00".into(),
                "#009e73".into(),
                "#cc79a7".into(),
                "#56b4e9".into(),
                "#d55e00".into(),
                "#f0e442".into(),
            ],
        },
        PaletteSpec {
            name: "Tol Bright".into(),
            kind: PaletteKind::Categorical,
            background: None,
            colors: vec![
                "#4477aa".into(),
                "#ee6677".into(),
                "#228833".into(),
                "#ccbb44".into(),
                "#66ccee".into(),
                "#aa3377".into(),
            ],
        },
        PaletteSpec {
            name: "Nature".into(),
            kind: PaletteKind::Categorical,
            background: None,
            colors: vec![
                "#e64b35".into(),
                "#4dbbd5".into(),
                "#00a087".into(),
                "#3c5488".into(),
                "#f39b7f".into(),
                "#8491b4".into(),
            ],
        },
        PaletteSpec {
            name: "Viridis".into(),
            kind: PaletteKind::Sequential,
            background: None,
            colors: vec!["#440154".into(), "#3b528b".into(), "#21918c".into(), "#5ec962".into(), "#fde725".into()],
        },
        PaletteSpec {
            name: "RdBu".into(),
            kind: PaletteKind::Diverging,
            background: None,
            colors: vec![
                "#2166ac".into(),
                "#67a9cf".into(),
                "#d1e5f0".into(),
                "#fddbc7".into(),
                "#ef8a62".into(),
                "#b2182b".into(),
            ],
        },
    ]
}

/// Where the project's own palettes are: `.garnish/palettes/`.
fn palettes_dir(workspace: &Path) -> std::path::PathBuf {
    kitchen_services::project::ProjectLayout::new(workspace, "garnish").app_dir().join("palettes")
}

/// Saves a custom palette into `.garnish/palettes/<slug>.json`.
pub fn save_custom_palette(workspace: &Path, palette: &PaletteSpec) -> Result<(), String> {
    let dir = palettes_dir(workspace);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let slug: String =
        palette.name.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect();
    let path = dir.join(format!("{}.json", slug.trim_matches('_')));
    let json = serde_json::to_string_pretty(palette).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

/// Loads any user-saved palettes from `.garnish/palettes/*.json`.
pub fn load_custom_palettes(workspace: &Path) -> Vec<PaletteSpec> {
    let dir = palettes_dir(workspace);
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in rd.filter_map(Result::ok) {
        if entry.path().extension().is_some_and(|e| e == "json")
            && let Ok(text) = std::fs::read_to_string(entry.path())
            && let Ok(pal) = serde_json::from_str::<PaletteSpec>(&text)
        {
            out.push(pal);
        }
    }
    out
}
