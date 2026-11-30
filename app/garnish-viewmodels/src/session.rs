//! Session state (`session.json`), live `pipeline.json` compilation, data-assumption checks
//! (`guide::assess`), paper/code report formatting, and colour palettes with CVD simulation.

use std::collections::BTreeMap;
use std::path::Path;

use garnish_core::Table;
use garnish_model::PortType;
use garnish_operations::guide;
use kitchen_contract::{Endpoint, Node, ParamValue, Pipeline};
use serde::{Deserialize, Serialize};

/// The plots a Statistics view draws, grouped as the R Graph Gallery groups them. A PCA or a
/// clustering is not a plot: it is a step that adds columns (PC1, PC2, cluster), drawn by a
/// scatter like any other columns.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatPlotKind {
    Histogram,
    #[default]
    Box,
    Violin,
    Strip,
    Bar,
    Scatter,
    Line,
}

/// A group of plots in the picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlotGroup {
    Distribution,
    Correlation,
    Ranking,
    Evolution,
}

impl PlotGroup {
    pub const ALL: [Self; 4] = [Self::Distribution, Self::Correlation, Self::Ranking, Self::Evolution];

    pub fn label(self) -> &'static str {
        match self {
            Self::Distribution => "Distribution",
            Self::Correlation => "Correlation",
            Self::Ranking => "Ranking",
            Self::Evolution => "Evolution",
        }
    }
}

impl StatPlotKind {
    pub const ALL: [Self; 7] = [Self::Histogram, Self::Box, Self::Violin, Self::Strip, Self::Scatter, Self::Bar, Self::Line];

    pub fn label(self) -> &'static str {
        match self {
            Self::Histogram => "Histogram",
            Self::Box => "Box",
            Self::Violin => "Violin",
            Self::Strip => "Strip",
            Self::Bar => "Bar ± CI",
            Self::Scatter => "Scatter",
            Self::Line => "Line",
        }
    }

    /// One line on what it shows (the picker's tooltip).
    pub fn hint(self) -> &'static str {
        match self {
            Self::Histogram => "How one measure is spread",
            Self::Box => "Median, quartiles and outliers per group",
            Self::Violin => "Each group's distribution as a density",
            Self::Strip => "Every value, per group",
            Self::Bar => "Group means with their 95% CI",
            Self::Scatter => "Two measures against each other",
            Self::Line => "A measure along an ordered x (time, dose)",
        }
    }

    pub fn group(self) -> PlotGroup {
        match self {
            Self::Histogram | Self::Box | Self::Violin | Self::Strip => PlotGroup::Distribution,
            Self::Scatter => PlotGroup::Correlation,
            Self::Bar => PlotGroup::Ranking,
            Self::Line => PlotGroup::Evolution,
        }
    }

    /// x is a second measure (numeric), not the groups.
    pub fn numeric_x(self) -> bool {
        matches!(self, Self::Scatter | Self::Line)
    }

    /// Draws one value per group (groups on x).
    pub fn by_groups(self) -> bool {
        matches!(self, Self::Box | Self::Violin | Self::Strip | Self::Bar)
    }

    pub fn supports_ci(self) -> bool {
        self.by_groups()
    }
}

/// One view inside the Statistics dock, serialized into `session.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatViewDoc {
    pub id: usize,
    /// The analysis this plot shows (Statistics); none: a free plot (Explore).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub analysis: Option<usize>,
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
    /// Its look: background, grid, axis lines, ticks, number format, legend, sizes.
    #[serde(default)]
    pub style: garnish_plot::PlotStyle,
    /// Parameters of its steps and its test, by op id (k, components, correction, …).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub step_params: BTreeMap<String, BTreeMap<String, ParamValue>>,
}

impl StatViewDoc {
    pub fn title(&self) -> String {
        let y = self.y.as_deref().unwrap_or("value");
        match self.kind {
            StatPlotKind::Scatter | StatPlotKind::Line => format!("{} · {y} vs {}", self.kind.label(), self.x.as_deref().unwrap_or("x")),
            StatPlotKind::Histogram => format!("Histogram · {y}"),
            _ => match self.groups.as_deref() {
                Some(g) => format!("{} · {y} by {g}", self.kind.label()),
                None => format!("{} · {y}", self.kind.label()),
            },
        }
    }

    /// Its steps in words (`PCA → k-means`), from the ops' titles.
    pub fn steps_label(&self) -> String {
        let defs = garnish_operations::defs();
        let title = |id: &str| defs.iter().find(|d| d.spec.id == id).map(|d| d.spec.title.clone()).unwrap_or_else(|| id.to_string());
        let mut parts: Vec<String> = self.transforms.iter().map(|t| title(t)).collect();
        if !self.test_id.is_empty() {
            parts.push(title(&self.test_id));
        }
        parts.join(" → ")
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
    /// The plots' background with this palette (`#rrggbb`); none: the theme's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
}

impl PaletteSpec {
    /// Applies the palette's background to a plot style that sets none (with text that reads on it).
    pub fn apply_background(&self, style: &mut garnish_plot::PlotStyle) {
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

/// Built-in publication palettes (Okabe–Ito default for colour-blind accessibility).
pub fn builtin_palettes() -> Vec<PaletteSpec> {
    vec![
        PaletteSpec {
            name: "Okabe-Ito".into(),
            kind: PaletteKind::Categorical,
            background: None,
            colors: vec![
                "#0072b2".into(), "#e69f00".into(), "#009e73".into(), "#cc79a7".into(),
                "#56b4e9".into(), "#d55e00".into(), "#f0e442".into(),
            ],
        },
        PaletteSpec {
            name: "Tol Bright".into(),
            kind: PaletteKind::Categorical,
            background: None,
            colors: vec![
                "#4477aa".into(), "#ee6677".into(), "#228833".into(),
                "#ccbb44".into(), "#66ccee".into(), "#aa3377".into(),
            ],
        },
        PaletteSpec {
            name: "Nature".into(),
            kind: PaletteKind::Categorical,
            background: None,
            colors: vec![
                "#e64b35".into(), "#4dbbd5".into(), "#00a087".into(),
                "#3c5488".into(), "#f39b7f".into(), "#8491b4".into(),
            ],
        },
        PaletteSpec {
            name: "Viridis".into(),
            kind: PaletteKind::Sequential,
            background: None,
            colors: vec![
                "#440154".into(), "#3b528b".into(), "#21918c".into(), "#5ec962".into(), "#fde725".into(),
            ],
        },
        PaletteSpec {
            name: "RdBu".into(),
            kind: PaletteKind::Diverging,
            background: None,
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

/// One statistical analysis: the op, what it compares (its inputs by role), its options, and
/// who computes it. Its plots are Statistics views pointing at it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalysisDoc {
    pub id: usize,
    /// The op (`garnish:welch_anova`).
    pub op: String,
    /// Each input parameter's column (a list of columns joined by ", ").
    #[serde(default)]
    pub inputs: BTreeMap<String, String>,
    /// The other parameters (alternative, correction, k, …); left out: the op's default.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, ParamValue>,
    /// Who computes it (`garnish`, or a plugin).
    #[serde(default = "garnish_provider")]
    pub provider: String,
}

fn garnish_provider() -> String {
    "garnish".into()
}

impl AnalysisDoc {
    /// Its name for people: the op and what it compares ("Welch's ANOVA · sepal_length by species").
    pub fn title(&self) -> String {
        let op = garnish_operations::defs().into_iter().find(|d| d.spec.id == self.op).map(|d| d.spec.title).unwrap_or_else(|| self.op.clone());
        let ins: Vec<&str> = garnish_operations::roles::inputs(&self.op).iter().filter_map(|r| self.inputs.get(r.param).map(String::as_str)).filter(|c| !c.is_empty()).collect();
        if ins.is_empty() { op } else { format!("{op} · {}", ins.join(", ")) }
    }

    /// The op's parameters from the inputs and the options.
    pub fn params(&self) -> BTreeMap<String, ParamValue> {
        let mut p = self.options.clone();
        for (k, v) in &self.inputs {
            if !v.is_empty() {
                p.insert(k.clone(), ParamValue::Text(v.clone()));
            }
        }
        p
    }

    /// Every required input is filled.
    pub fn ready(&self) -> bool {
        garnish_operations::roles::inputs(&self.op).iter().all(|r| r.optional || self.inputs.get(r.param).is_some_and(|v| !v.is_empty()))
    }
}

/// Complete serializable session document (`session.json`), which compiles live to `pipeline.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SessionDoc {
    pub source: Option<String>,
    pub palette: String,
    /// Plots: Explore's free plots, and each analysis's (`analysis` set).
    pub views: Vec<StatViewDoc>,
    /// The Statistics analyses.
    #[serde(default)]
    pub analyses: Vec<AnalysisDoc>,
}

impl Default for SessionDoc {
    fn default() -> Self {
        Self { source: None, palette: "Okabe-Ito".into(), views: Vec::new(), analyses: Vec::new() }
    }
}

impl SessionDoc {
    /// The session as a `kitchen_contract::Pipeline` that can run headless or be chained in
    /// `kitchen-orchestrate`: the table as its source, each analysis a node writing its result,
    /// each plot's column steps (PCA, clustering) nodes writing the columns they add.
    pub fn compile_pipeline(&self) -> Pipeline {
        let mut g = Pipeline::new(garnish_model::APP);
        g.sources.insert("table".into(), PortType::Table.contract());
        let defs = garnish_operations::defs();
        let takes = |op: &str, k: &str| defs.iter().find(|d| d.spec.id == op).is_some_and(|d| d.spec.params.iter().any(|p| p.name == k));
        for a in &self.analyses {
            let id = format!("a{}", a.id);
            let mut node = Node::new(a.op.clone());
            for (k, v) in a.params() {
                if takes(&a.op, &k) {
                    node = node.with(k, v);
                }
            }
            g.nodes.insert(id.clone(), node);
            g.connect(Endpoint::source("table"), Endpoint::port(id.clone(), "table"));
            g.outputs.insert(id.clone(), Endpoint::port(id, "result"));
        }
        for view in &self.views {
            let mut upstream = Endpoint::source("table");
            let mut feed = view.columns.clone();
            for (ti, op) in view.transforms.iter().enumerate() {
                let nid = format!("v{}_step{}", view.id, ti + 1);
                let mut node = Node::new(op.clone());
                for (k, v) in view.step_params.get(op).cloned().unwrap_or_default() {
                    node = node.with(k, v);
                }
                if !feed.is_empty() && takes(op, "columns") {
                    node.params.entry("columns".into()).or_insert(ParamValue::Text(feed.join(", ")));
                }
                g.nodes.insert(nid.clone(), node);
                g.connect(upstream, Endpoint::port(nid.clone(), "table"));
                upstream = Endpoint::port(nid.clone(), "result");
                // The next step reads what this one wrote (its scores)
                feed = Vec::new();
                g.outputs.insert(nid.clone(), Endpoint::port(nid, "result"));
            }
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
            analyses: Vec::new(),
            views: vec![StatViewDoc {
                id: 1,
                analysis: None,
                kind: StatPlotKind::Scatter,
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
                step_params: Default::default(),
                style: Default::default(),
            }],
        };
        let mut doc = doc;
        doc.analyses.push(AnalysisDoc {
            id: 1,
            op: "garnish:welch_anova".into(),
            inputs: BTreeMap::from([("value".into(), "sepal_length".into()), ("by".into(), "species".into())]),
            options: BTreeMap::new(),
            provider: "garnish".into(),
        });
        let p = doc.compile_pipeline();
        // The analysis, and the plot's two column steps (PCA, then k-means on its scores)
        assert_eq!(p.nodes.len(), 3, "{:?}", p.nodes.keys().collect::<Vec<_>>());
        assert!(p.nodes.contains_key("a1"));
        assert!(p.nodes.contains_key("v1_step1") && p.nodes.contains_key("v1_step2"));
        assert_eq!(p.nodes["a1"].params.get("by"), Some(&ParamValue::Text("species".into())));
        assert!(doc.analyses[0].ready());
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
