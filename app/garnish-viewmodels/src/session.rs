//! Session state (`session.json`), live `pipeline.json` compilation, data-assumption checks
//! (`guide::assess`), paper/code report formatting, and colour palettes with CVD simulation.

use std::collections::BTreeMap;
use std::path::Path;

use garnish_core::Table;
use garnish_model::PortType;
use garnish_operations::guide;
use kitchen_contract::{Endpoint, Node, ParamValue, Pipeline};
use serde::{Deserialize, Serialize};

/// Plot types offered in the Statistics dock (`ggplot`-driven aesthetics).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatPlotKind {
    #[default]
    Box,
    Violin,
    Strip,
    Bar,
    Scatter,
    Histogram,
    PcaMap,
    Qq,
}

impl StatPlotKind {
    pub const ALL: [Self; 8] = [
        Self::Box,
        Self::Violin,
        Self::Strip,
        Self::Bar,
        Self::Scatter,
        Self::Histogram,
        Self::PcaMap,
        Self::Qq,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Box => "Box",
            Self::Violin => "Violin",
            Self::Strip => "Strip",
            Self::Bar => "Bar ± CI",
            Self::Scatter => "Scatter",
            Self::Histogram => "Hist",
            Self::PcaMap => "PCA map",
            Self::Qq => "Q–Q",
        }
    }

    pub fn supports_ci(self) -> bool {
        matches!(self, Self::Box | Self::Violin | Self::Strip | Self::Bar)
    }
}

/// One view inside the Statistics dock, serialized into `session.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatViewDoc {
    pub id: usize,
    pub kind: StatPlotKind,
    pub x: Option<String>,
    pub y: Option<String>,
    pub groups: Option<String>,
    pub color_by: Option<String>,
    pub pair_by: Option<String>,
    pub columns: Vec<String>,
    pub show_points: bool,
    pub show_ci: bool,
    /// Optional pre-plot data transforms (e.g. `garnish:pca`, `garnish:kmeans`) run before plotting.
    pub transforms: Vec<String>,
    /// Statistical test op attached to this view (e.g. `garnish:welch_anova`).
    pub test_id: String,
    /// Provider name (`"garnish"` or a `.garnish/ops/*.py` script id).
    pub provider: String,
    /// Whether to draw test brackets / fit lines directly on the plot.
    pub draw_overlay: bool,
}

impl StatViewDoc {
    pub fn title(&self) -> String {
        match self.kind {
            StatPlotKind::PcaMap => format!("PCA map · {} measures", self.columns.len().max(2)),
            StatPlotKind::Scatter => {
                let x = self.x.as_deref().unwrap_or("x");
                let y = self.y.as_deref().unwrap_or("y");
                format!("Scatter · {y} vs {x}")
            }
            _ => {
                let y = self.y.as_deref().unwrap_or("value");
                match self.groups.as_deref() {
                    Some(g) => format!("{} · {y} by {g}", self.kind.label()),
                    None => format!("{} · {y}", self.kind.label()),
                }
            }
        }
    }
}

/// Colour palette category.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaletteSpec {
    pub name: String,
    pub kind: PaletteKind,
    pub colors: Vec<String>,
}

/// Built-in publication palettes (Okabe–Ito default for colour-blind accessibility).
pub fn builtin_palettes() -> Vec<PaletteSpec> {
    vec![
        PaletteSpec {
            name: "Okabe-Ito".into(),
            kind: PaletteKind::Categorical,
            colors: vec![
                "#0072b2".into(), "#e69f00".into(), "#009e73".into(), "#cc79a7".into(),
                "#56b4e9".into(), "#d55e00".into(), "#f0e442".into(),
            ],
        },
        PaletteSpec {
            name: "Tol Bright".into(),
            kind: PaletteKind::Categorical,
            colors: vec![
                "#4477aa".into(), "#ee6677".into(), "#228833".into(),
                "#ccbb44".into(), "#66ccee".into(), "#aa3377".into(),
            ],
        },
        PaletteSpec {
            name: "Nature".into(),
            kind: PaletteKind::Categorical,
            colors: vec![
                "#e64b35".into(), "#4dbbd5".into(), "#00a087".into(),
                "#3c5488".into(), "#f39b7f".into(), "#8491b4".into(),
            ],
        },
        PaletteSpec {
            name: "Viridis".into(),
            kind: PaletteKind::Sequential,
            colors: vec![
                "#440154".into(), "#3b528b".into(), "#21918c".into(), "#5ec962".into(), "#fde725".into(),
            ],
        },
        PaletteSpec {
            name: "RdBu".into(),
            kind: PaletteKind::Diverging,
            colors: vec![
                "#2166ac".into(), "#67a9cf".into(), "#d1e5f0".into(),
                "#fddbc7".into(), "#ef8a62".into(), "#b2182b".into(),
            ],
        },
    ]
}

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

/// Harmony rules for the Adobe-Express-style colour wheel creator.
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

/// Saves a custom palette into `.garnish/palettes/<slug>.json`.
pub fn save_custom_palette(workspace: &Path, palette: &PaletteSpec) -> Result<(), String> {
    let dir = workspace.join(".garnish").join("palettes");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let slug: String = palette
        .name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' })
        .collect();
    let path = dir.join(format!("{}.json", slug.trim_matches('_')));
    let json = serde_json::to_string_pretty(palette).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| e.to_string())
}

/// Loads any user-saved palettes from `.garnish/palettes/*.json`.
pub fn load_custom_palettes(workspace: &Path) -> Vec<PaletteSpec> {
    let dir = workspace.join(".garnish").join("palettes");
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

/// Complete serializable session document (`session.json`), which compiles live to `pipeline.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionDoc {
    pub source: Option<String>,
    pub palette: String,
    pub views: Vec<StatViewDoc>,
}

impl Default for SessionDoc {
    fn default() -> Self {
        Self { source: None, palette: "Okabe-Ito".into(), views: Vec::new() }
    }
}

impl SessionDoc {
    /// Compiles every view's pre-plot transforms and statistical tests into a `kitchen_contract::Pipeline`
    /// that can run headless or be chained in `kitchen-orchestrate`.
    pub fn compile_pipeline(&self) -> Pipeline {
        let mut g = Pipeline::new(garnish_model::APP);
        g.sources.insert("table".into(), PortType::Table.contract());
        for (vi, view) in self.views.iter().enumerate() {
            let mut upstream = Endpoint::source("table");
            for (ti, transform_id) in view.transforms.iter().enumerate() {
                let nid = format!("v{}_prep{}", vi + 1, ti + 1);
                let mut node = Node::new(transform_id.clone());
                if !view.columns.is_empty() {
                    node = node.with("columns", ParamValue::Text(view.columns.join(", ")));
                }
                g.nodes.insert(nid.clone(), node);
                g.connect(upstream, Endpoint::port(nid.clone(), "table"));
                upstream = Endpoint::port(nid, "result");
            }
            let tid = format!("v{}_test", vi + 1);
            let mut node = Node::new(view.test_id.clone());
            if let Some(y) = &view.y {
                node = node.with("value", ParamValue::Text(y.clone()));
            }
            if let Some(by) = &view.groups {
                node = node.with("by", ParamValue::Text(by.clone()));
            }
            g.nodes.insert(tid.clone(), node);
            g.connect(upstream, Endpoint::port(tid.clone(), "table"));
            g.outputs.insert(tid.clone(), Endpoint::port(tid, "result"));
        }
        g
    }
}

/// One live data assumption check displayed at the top of the Results panel.
#[derive(Debug, Clone)]
pub struct DataCheckItem {
    pub name: String,
    pub value: String,
    pub note: String,
    pub pass: bool,
}

/// Runs `garnish_operations::guide::assess` on `(table, y, by)` and formats human-readable checks.
pub fn compute_data_checks(table: &Table, y: &str, by: Option<&str>) -> Vec<DataCheckItem> {
    let by_slice: Vec<&str> = by.into_iter().collect();
    let a = guide::assess(table, y, &by_slice);
    let mut out = Vec::new();

    // 1. Normality (Shapiro-Wilk)
    let norm_vals: Vec<String> = a
        .normality
        .iter()
        .map(|(grp, p)| match p {
            Some(pv) if *pv < 0.001 => format!("{grp}: p < .001"),
            Some(pv) => format!("{grp}: p = {pv:.2}"),
            None => format!("{grp}: n/a"),
        })
        .collect();
    let norm_ok = a.normal_enough();
    out.push(DataCheckItem {
        name: "Normality (Shapiro–Wilk)".into(),
        value: if norm_vals.is_empty() { "Not computed".into() } else { norm_vals.join(" · ") },
        note: if norm_ok {
            "Consistent with normal distribution (or n ≥ 30 per group)".into()
        } else {
            "Deviates from normality → consider Kruskal–Wallis or Mann–Whitney".into()
        },
        pass: norm_ok,
    });

    // 2. Equal spread (SD ratio)
    if let Some(ratio) = a.spread_ratio {
        let eq = a.equal_spread();
        out.push(DataCheckItem {
            name: "Equal spread (SD ratio)".into(),
            value: format!("{ratio:.2}× (largest SD / smallest SD)"),
            note: if eq {
                "Within 1.5× threshold — standard ANOVA or Welch valid".into()
            } else {
                "Exceeds 1.5× → Welch's ANOVA / Welch t recommended".into()
            },
            pass: eq,
        });
    }

    // 3. Sample size
    out.push(DataCheckItem {
        name: "Sample size".into(),
        value: format!("{} rows total (smallest group n = {})", table.height(), a.min_n),
        note: if a.min_n >= 10 {
            "Adequate sample size per group".into()
        } else {
            "Small group size — prefer exact or non-parametric tests".into()
        },
        pass: a.min_n >= 10,
    });
    out
}

/// Formats reproducible paper text, Python snippet, and CLI command for an analysis.
pub struct PaperReport {
    pub results_text: String,
    pub python_code: String,
    pub cli_command: String,
}

pub fn build_paper_report(
    table_name: &str,
    op_id: &str,
    headline: &str,
    y: &str,
    by: Option<&str>,
) -> PaperReport {
    let short = op_id.strip_prefix("garnish:").unwrap_or(op_id);
    let results_text = match by {
        Some(g) => format!("Analysis of {y} across {g} ({short}) yielded: {headline}."),
        None => format!("Analysis of {y} ({short}) yielded: {headline}."),
    };
    let by_py = match by {
        Some(g) => format!(", by=[\"{g}\"]"),
        None => String::new(),
    };
    let python_code = format!(
        "import garnish\nt = garnish.read_table(\"{table_name}\")\nres = garnish.{short}(t, \"{y}\"{by_py})"
    );
    let by_cli = match by {
        Some(g) => format!(" --by {g}"),
        None => String::new(),
    };
    let cli_command = format!("garnish run {op_id} --table \"{table_name}\" --value {y}{by_cli}");
    PaperReport { results_text, python_code, cli_command }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_compiles_valid_pipeline() {
        let doc = SessionDoc {
            source: Some("iris.parquet".into()),
            palette: "Okabe-Ito".into(),
            views: vec![StatViewDoc {
                id: 1,
                kind: StatPlotKind::PcaMap,
                x: Some("PC1".into()),
                y: Some("PC2".into()),
                groups: Some("cluster".into()),
                color_by: Some("cluster".into()),
                pair_by: None,
                columns: vec!["sepal_length".into(), "sepal_width".into()],
                show_points: true,
                show_ci: false,
                transforms: vec!["garnish:pca".into(), "garnish:kmeans".into()],
                test_id: "garnish:describe".into(),
                provider: "garnish".into(),
                draw_overlay: true,
            }],
        };
        let p = doc.compile_pipeline();
        assert_eq!(p.nodes.len(), 3);
        assert!(p.nodes.contains_key("v1_prep1"));
        assert!(p.nodes.contains_key("v1_prep2"));
        assert!(p.nodes.contains_key("v1_test"));
    }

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
