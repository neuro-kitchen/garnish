//! The figure: a grammar of graphics, as ggplot's, written as data. A [`Figure`] maps columns to
//! aesthetics ([`Aes`]: x, y, colour, group, ymin, ymax) and stacks [`Layer`]s; each layer draws a
//! [`Geom`] from its data after a [`Stat`] (identity, a summary, bins, a box plot's five numbers)
//! and a [`Position`] (dodge, jitter). Scales, labels, theme and size complete it.
//!
//! A figure is plain serde data: it saves as JSON next to its data, reopens, re-styles, and is
//! versioned ([`FIGURE_VERSION`]) like every document that outlives its code.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The version of the figure format this code writes and reads.
pub const FIGURE_VERSION: u32 = 1;

/// Columns mapped to what a mark shows. A layer's mapping adds to, and overrides, the figure's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Aes {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<String>,
    /// Colour (and fill, for bars and boxes) by this column's groups.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// Groups without a colour (one line per animal).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// An error bar's ends, when the data has them already (else a summary computes them).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ymin: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ymax: Option<String>,
}

impl Aes {
    /// The figure's mapping with this layer's on top.
    pub fn over(&self, base: &Aes) -> Aes {
        let pick = |own: &Option<String>, base: &Option<String>| own.clone().or_else(|| base.clone());
        Aes {
            x: pick(&self.x, &base.x),
            y: pick(&self.y, &base.y),
            color: pick(&self.color, &base.color),
            group: pick(&self.group, &base.group),
            ymin: pick(&self.ymin, &base.ymin),
            ymax: pick(&self.ymax, &base.ymax),
        }
    }
}

/// What a layer draws.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Geom {
    Point,
    Line,
    /// Bars from zero (by default the mean of each group).
    Bar,
    /// Vertical intervals with caps (by default mean ± SEM).
    ErrorBar,
    /// Median, quartiles, whiskers to 1.5 IQR, outliers.
    BoxPlot,
    /// Kernel density violin plot per group.
    Violin,
    /// Counts of x in bins.
    Histogram,
}

/// The interval a summary draws around the mean.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Interval {
    /// Mean ± standard error (ggplot's `mean_se`).
    #[default]
    MeanSem,
    /// Mean ± standard deviation.
    MeanSd,
    /// Mean and its 95 % confidence interval (Student's t).
    MeanCi,
}

/// What a layer computes from its data before drawing.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "stat", rename_all = "snake_case")]
pub enum Stat {
    /// The data as it is.
    Identity,
    /// One mean per x (and colour), with an interval.
    Summary {
        #[serde(default)]
        interval: Interval,
    },
    /// Counts of x in `bins` equal bins.
    Bin { bins: usize },
    /// The five numbers of a box plot, and the outliers.
    BoxPlot,
    /// Gaussian kernel density estimate along y (for violin plots).
    Density {
        #[serde(default = "default_density_points")]
        points: usize,
    },
}

fn default_density_points() -> usize {
    48
}

impl Geom {
    /// The stat a geom uses when the layer names none: a scientist's default (bars and error bars
    /// show mean ± SEM; ggplot's `geom_bar` would count rows).
    pub fn default_stat(self) -> Stat {
        match self {
            Geom::Point | Geom::Line => Stat::Identity,
            Geom::Bar | Geom::ErrorBar => Stat::Summary { interval: Interval::MeanSem },
            Geom::BoxPlot => Stat::BoxPlot,
            Geom::Violin => Stat::Density { points: default_density_points() },
            Geom::Histogram => Stat::Bin { bins: 30 },
        }
    }
}

/// How a layer's marks are placed within their x.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "position", rename_all = "snake_case")]
pub enum Position {
    Identity,
    /// Colours side by side within each x, over `width` of the band.
    Dodge {
        width: f64,
    },
    /// A random offset (from `seed`: the same figure every time) of up to ±`width` / 2 of the band
    /// in x and ±`height` / 2 data units in y.
    Jitter {
        width: f64,
        #[serde(default)]
        height: f64,
        #[serde(default)]
        seed: u64,
    },
}

/// A layer's own look; `None` takes the theme's.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Style {
    /// Point radius, line width (pixels).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alpha: Option<f64>,
    /// Bar, box and cap width, as a share of the band.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<f64>,
    /// One colour for the whole layer (`#2b6cb0`), when colour is not mapped.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// One layer of marks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Layer {
    pub geom: Geom,
    #[serde(default)]
    pub aes: Aes,
    /// `None`: the geom's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stat: Option<Stat>,
    /// `None`: identity, or dodge for bars, error bars and boxes coloured within x.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position: Option<Position>,
    #[serde(default)]
    pub style: Style,
}

impl Layer {
    /// The layer's stat, or its geom's default.
    pub fn effective_stat(&self) -> Stat {
        self.stat.unwrap_or_else(|| self.geom.default_stat())
    }
}

/// How data values become positions.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Transform {
    #[default]
    Linear,
    Log10,
}

/// A position scale (x or y).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ScaleSpec {
    #[serde(default)]
    pub transform: Transform,
    /// Fixed ends, in data units; `None`: from the data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub limits: Option<(f64, f64)>,
}

/// Words on the figure; `None` takes the column's label (with its unit).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Labels {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

/// A significance bracket annotation comparing two x levels (e.g. `wt` vs `ko`, `"**"` or `"p = 0.004"`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Bracket {
    pub start: String,
    pub end: String,
    pub label: String,
    /// Explicit y position in data units; `None` stacks automatically above the data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
}

/// Multi-panel faceting (`facet_wrap` or `facet_grid`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "facet", rename_all = "snake_case")]
pub enum Facet {
    Wrap {
        by: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ncol: Option<usize>,
    },
    Grid {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rows: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cols: Option<String>,
    },
}

/// The built-in looks (`crate::theme`), including journal publication presets.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ThemeName {
    #[default]
    Light,
    Dark,
    Nature,
    Science,
    Cell,
    Minimal,
}

/// How numbers on the axes are written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum NumberFormat {
    /// Plain, with the decimals the step needs.
    #[default]
    Auto,
    /// Plain, with a fixed number of decimals.
    Plain,
    /// Scientific (1.2e3).
    Scientific,
}

/// Where the colour legend goes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LegendPosition {
    #[default]
    Right,
    None,
}

/// Direction of axis tick marks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TickDirection {
    #[default]
    Out,
    In,
    None,
}

/// A figure's look beyond its theme: what a person sets per plot (each field left out keeps the
/// theme's).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PlotStyle {
    /// The background (`#ffffff`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<String>,
    /// Text and axis colour.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub foreground: Option<String>,
    /// Font family override (`"Inter"`, `"Helvetica"`, `"Georgia"`, `"JetBrains Mono"`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_family: Option<String>,
    /// Horizontal grid lines (on by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub grid: Option<bool>,
    /// The axis lines and tick marks (on by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub axis_lines: Option<bool>,
    /// About how many ticks on the y axis (6 by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ticks: Option<usize>,
    /// X-axis tick label rotation angle in degrees (0, 30, 45, 90).
    #[serde(default)]
    pub tick_angle: u16,
    /// Direction of axis tick marks (`Out`, `In`, `None`).
    #[serde(default)]
    pub tick_direction: TickDirection,
    /// How tick numbers are written.
    #[serde(default)]
    pub number_format: NumberFormat,
    /// Decimals for `Plain` and `Scientific`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub decimals: Option<usize>,
    /// Where the legend goes.
    #[serde(default)]
    pub legend: LegendPosition,
    /// Text size, as a factor of the theme's (1 by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font_scale: Option<f64>,
    /// Point size, as a factor of the theme's (1 by default).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub point_scale: Option<f64>,
}

/// A figure.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Figure {
    pub schema_version: u32,
    /// The mapping every layer starts from.
    #[serde(default)]
    pub aes: Aes,
    pub layers: Vec<Layer>,
    #[serde(default)]
    pub x: ScaleSpec,
    #[serde(default)]
    pub y: ScaleSpec,
    #[serde(default)]
    pub labels: Labels,
    #[serde(default)]
    pub theme: ThemeName,
    /// Optional multi-panel faceting (`facet_wrap` / `facet_grid`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facet: Option<Facet>,
    /// The look a person set (background, grid, ticks, number format, legend, sizes).
    #[serde(default)]
    pub style: PlotStyle,
    /// The colours of the colour levels, in order (empty: the theme's palette).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub palette: Vec<String>,
    /// Optional significance brackets drawn above groups.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub brackets: Vec<Bracket>,
    /// Size in pixels (CSS pixels; 1/96 inch on paper).
    #[serde(default = "default_width")]
    pub width: f64,
    #[serde(default = "default_height")]
    pub height: f64,
}

fn default_width() -> f64 {
    640.0
}

fn default_height() -> f64 {
    420.0
}

impl Default for Figure {
    fn default() -> Self {
        Self {
            schema_version: FIGURE_VERSION,
            aes: Aes::default(),
            layers: Vec::new(),
            x: ScaleSpec::default(),
            y: ScaleSpec::default(),
            labels: Labels::default(),
            theme: ThemeName::default(),
            facet: None,
            style: PlotStyle::default(),
            palette: Vec::new(),
            brackets: Vec::new(),
            width: default_width(),
            height: default_height(),
        }
    }
}

impl Figure {
    /// What is wrong with the figure before any data is read: its version, its layers, the
    /// aesthetics each layer's geom needs.
    pub fn check(&self) -> Result<(), String> {
        if self.schema_version > FIGURE_VERSION {
            return Err(format!(
                "figure version {} is newer than this garnish reads ({FIGURE_VERSION})",
                self.schema_version
            ));
        }
        if self.layers.is_empty() {
            return Err("a figure needs at least one layer".into());
        }
        if !(self.width > 0.0 && self.height > 0.0) {
            return Err(format!("size {} × {} is not positive", self.width, self.height));
        }
        for (i, layer) in self.layers.iter().enumerate() {
            let aes = layer.aes.over(&self.aes);
            if aes.x.is_none() {
                return Err(format!("layer {i} ({:?}) maps no x", layer.geom));
            }
            let needs_y = !matches!(layer.effective_stat(), Stat::Bin { .. });
            if needs_y && aes.y.is_none() {
                return Err(format!("layer {i} ({:?}) maps no y", layer.geom));
            }
            if layer.geom == Geom::ErrorBar
                && layer.effective_stat() == Stat::Identity
                && (aes.ymin.is_none() || aes.ymax.is_none())
            {
                return Err(format!("layer {i}: error bars from the data need ymin and ymax (or a summary stat)"));
            }
            if let Stat::Bin { bins: 0 } = layer.effective_stat() {
                return Err(format!("layer {i}: zero bins"));
            }
        }
        Ok(())
    }
}
