//! From figure and table to marks: each layer's stat (identity, summary, bins, box plot), then its
//! position (dodge, jitter). The result is data, not pixels: [`Built::layer_table`] gives any
//! layer's computed values back as a table (ggplot's `layer_data`), so the numbers behind a figure
//! can always be extracted, and the statistics are `garnish-ops`' own, the same as the analysis'.

use std::collections::BTreeMap;

use garnish_core::{ColumnData, Table};
use garnish_ops::describe::{Describe, quantile_sorted, summarize};

use crate::error::{PlotError, PlotResult};
use crate::spec::{Aes, Facet, Figure, Geom, Interval, Layer, Position, Stat, Style};

mod layer;
mod table;
#[cfg(test)]
mod tests;

use layer::build_layer;

/// Where a mark sits along x.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum XValue {
    /// A group's band (its index among the x levels).
    Level(usize),
    Number(f64),
}

/// A box plot's numbers.
#[derive(Debug, Clone, PartialEq)]
pub struct BoxStats {
    pub lower: f64,
    pub q1: f64,
    pub median: f64,
    pub q3: f64,
    pub upper: f64,
    pub outliers: Vec<f64>,
}

/// A violin's Gaussian KDE curve: `(y, density)` normalized so max density = 1.0, plus median.
#[derive(Debug, Clone, PartialEq)]
pub struct ViolinStats {
    pub samples: Vec<(f64, f64)>,
    pub median: f64,
}

/// One mark of a layer, in data units (offsets in bands for discrete x).
#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub x: XValue,
    /// Shift within the band (discrete x, in bands) or in data units (continuous x).
    pub x_offset: f64,
    /// A bin's right edge (histograms).
    pub x_end: Option<f64>,
    pub y: f64,
    pub ymin: Option<f64>,
    pub ymax: Option<f64>,
    /// The colour level, when colour is mapped.
    pub color: Option<usize>,
    /// What connects marks into a line.
    pub group: String,
    /// Width as a share of the band (bars, boxes, violins, caps).
    pub width: f64,
    pub boxplot: Option<BoxStats>,
    pub violin: Option<ViolinStats>,
}

/// A layer, computed.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltLayer {
    pub geom: Geom,
    pub marks: Vec<Mark>,
    pub style: Style,
}

/// One panel in a faceted figure.
#[derive(Debug, Clone, PartialEq)]
pub struct BuiltPanel {
    pub label: String,
    pub row: usize,
    pub col: usize,
    pub layers: Vec<BuiltLayer>,
}

/// How x is laid out across the figure.
#[derive(Debug, Clone, PartialEq)]
pub enum XKind {
    Discrete(Vec<String>),
    Continuous,
}

/// A figure, computed: every layer's marks, the x layout, the colour levels, the axis titles.
#[derive(Debug, Clone, PartialEq)]
pub struct Built {
    pub x: XKind,
    pub colors: Vec<String>,
    pub layers: Vec<BuiltLayer>,
    /// Non-empty when `figure.facet` is set; each panel holds the subset's built layers.
    pub panels: Vec<BuiltPanel>,
    pub facet_rows: usize,
    pub facet_cols: usize,
    pub x_title: String,
    pub y_title: String,
    pub color_title: Option<String>,
    /// Whether the y axis starts at zero (bars, counts).
    pub y_zero: bool,
}

/// A column's labels, and its numbers when every non-empty label is one (else it is discrete).
fn column(table: &Table, name: &str) -> PlotResult<(Vec<String>, Option<Vec<Option<f64>>>)> {
    let labels = table.labels(name)?;
    let numbers = table.values(name).ok().filter(|v| v.iter().zip(&labels).all(|(n, l)| n.is_some() || l.is_empty()));
    Ok((labels, numbers))
}

/// Levels in the order they first appear (empty labels left out).
fn levels(labels: &[String]) -> Vec<String> {
    let mut seen = Vec::new();
    for l in labels {
        if !l.is_empty() && !seen.contains(l) {
            seen.push(l.clone());
        }
    }
    seen
}

/// A small, seeded generator (splitmix64): the same jitter every time a figure is drawn.
struct Jitter(u64);

impl Jitter {
    /// A number in [−0.5, 0.5).
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        (z >> 11) as f64 / (1u64 << 53) as f64 - 0.5
    }
}

/// Computes `figure` over `table`.
pub fn build(figure: &Figure, table: &Table) -> PlotResult<Built> {
    figure.check().map_err(PlotError::Figure)?;
    // x is discrete unless every layer's x column is numeric
    let x_names: Vec<String> = figure.layers.iter().map(|l| l.aes.over(&figure.aes).x.expect("checked")).collect();
    let mut discrete_levels: Vec<String> = Vec::new();
    let mut continuous = true;
    for name in &x_names {
        let (labels, numbers) = column(table, name)?;
        if numbers.is_none() {
            continuous = false;
        }
        for level in levels(&labels) {
            if !discrete_levels.contains(&level) {
                discrete_levels.push(level);
            }
        }
    }
    let x = if continuous { XKind::Continuous } else { XKind::Discrete(discrete_levels) };
    // Colour levels across layers
    let mut colors: Vec<String> = Vec::new();
    for layer in &figure.layers {
        if let Some(c) = &layer.aes.over(&figure.aes).color {
            for level in levels(&table.labels(c)?) {
                if !colors.contains(&level) {
                    colors.push(level);
                }
            }
        }
    }
    let layers = figure
        .layers
        .iter()
        .map(|layer| build_layer(layer, &layer.aes.over(&figure.aes), table, &x, &colors, None))
        .collect::<PlotResult<Vec<_>>>()?;

    let (panels, facet_rows, facet_cols) = match &figure.facet {
        None => (Vec::new(), 1, 1),
        Some(Facet::Wrap { by, ncol }) => {
            let f_labels = table.labels(by)?;
            let f_levels = levels(&f_labels);
            let count = f_levels.len().max(1);
            let cols = ncol.unwrap_or_else(|| (count as f64).sqrt().ceil() as usize).max(1);
            let rows_n = count.div_ceil(cols);
            let mut panels = Vec::with_capacity(f_levels.len());
            for (idx, level) in f_levels.iter().enumerate() {
                let mask: Vec<bool> = f_labels.iter().map(|l| l == level).collect();
                let panel_layers = figure
                    .layers
                    .iter()
                    .map(|layer| build_layer(layer, &layer.aes.over(&figure.aes), table, &x, &colors, Some(&mask)))
                    .collect::<PlotResult<Vec<_>>>()?;
                panels.push(BuiltPanel {
                    label: level.clone(),
                    row: idx / cols,
                    col: idx % cols,
                    layers: panel_layers,
                });
            }
            (panels, rows_n, cols)
        }
        Some(Facet::Grid { rows: row_col, cols: col_col }) => {
            let r_labels = match row_col {
                Some(c) => table.labels(c)?,
                None => vec![String::new(); table.height()],
            };
            let c_labels = match col_col {
                Some(c) => table.labels(c)?,
                None => vec![String::new(); table.height()],
            };
            let r_levels = if row_col.is_some() { levels(&r_labels) } else { vec![String::new()] };
            let c_levels = if col_col.is_some() { levels(&c_labels) } else { vec![String::new()] };
            let mut panels = Vec::with_capacity(r_levels.len() * c_levels.len());
            for (ri, rl) in r_levels.iter().enumerate() {
                for (ci, cl) in c_levels.iter().enumerate() {
                    let mask: Vec<bool> = (0..table.height())
                        .map(|i| (row_col.is_none() || &r_labels[i] == rl) && (col_col.is_none() || &c_labels[i] == cl))
                        .collect();
                    let label = match (row_col.is_some(), col_col.is_some()) {
                        (true, true) => format!("{rl} | {cl}"),
                        (true, false) => rl.clone(),
                        (false, true) => cl.clone(),
                        (false, false) => String::new(),
                    };
                    let panel_layers = figure
                        .layers
                        .iter()
                        .map(|layer| build_layer(layer, &layer.aes.over(&figure.aes), table, &x, &colors, Some(&mask)))
                        .collect::<PlotResult<Vec<_>>>()?;
                    panels.push(BuiltPanel { label, row: ri, col: ci, layers: panel_layers });
                }
            }
            (panels, r_levels.len().max(1), c_levels.len().max(1))
        }
    };

    let first = figure.layers[0].aes.over(&figure.aes);
    let histogram = matches!(figure.layers[0].effective_stat(), Stat::Bin { .. });
    let y_title = figure.labels.y.clone().unwrap_or_else(|| match (&first.y, histogram) {
        (_, true) => "count".into(),
        (Some(y), false) => table.axis_label(y),
        (None, false) => String::new(),
    });
    Ok(Built {
        x_title: figure.labels.x.clone().unwrap_or_else(|| table.axis_label(first.x.as_deref().expect("checked"))),
        y_title,
        color_title: figure.labels.color.clone().or_else(|| first.color.as_deref().map(|c| table.axis_label(c))),
        y_zero: figure.layers.iter().any(|l| matches!(l.geom, Geom::Bar | Geom::Histogram)),
        x,
        colors,
        layers,
        panels,
        facet_rows,
        facet_cols,
    })
}

/// One row of the layer's data: where it is, its value, its colour level and line group.
struct Row {
    x: XValue,
    y: Option<f64>,
    ymin: Option<f64>,
    ymax: Option<f64>,
    color: Option<usize>,
    group: String,
}

fn rows(aes: &Aes, table: &Table, x: &XKind, colors: &[String], mask: Option<&[bool]>) -> PlotResult<Vec<Row>> {
    let x_name = aes.x.as_deref().expect("checked");
    let (x_labels, x_numbers) = column(table, x_name)?;
    let y = match &aes.y {
        Some(name) => table.values(name)?,
        None => vec![None; table.height()],
    };
    let optional = |name: &Option<String>| -> PlotResult<Vec<Option<f64>>> {
        Ok(match name {
            Some(n) => table.values(n)?,
            None => vec![None; table.height()],
        })
    };
    let (ymin, ymax) = (optional(&aes.ymin)?, optional(&aes.ymax)?);
    let color = match &aes.color {
        Some(c) => table.labels(c)?,
        None => vec![String::new(); table.height()],
    };
    let group = match &aes.group {
        Some(g) => table.labels(g)?,
        None => color.clone(),
    };
    let mut out = Vec::with_capacity(table.height());
    for row in 0..table.height() {
        if let Some(m) = mask
            && !m[row]
        {
            continue;
        }
        let xv = match x {
            XKind::Continuous => match x_numbers.as_ref().and_then(|n| n[row]) {
                Some(v) => XValue::Number(v),
                None => continue,
            },
            XKind::Discrete(levels) => match levels.iter().position(|l| *l == x_labels[row]) {
                Some(i) => XValue::Level(i),
                None => continue,
            },
        };
        out.push(Row {
            x: xv,
            y: y[row],
            ymin: ymin[row],
            ymax: ymax[row],
            color: colors.iter().position(|c| *c == color[row]),
            group: group[row].clone(),
        });
    }
    Ok(out)
}

/// The key a row is summarised under: its x (as bits, for numbers) and colour.
fn key(row: &Row) -> (i64, u64, Option<usize>) {
    match row.x {
        XValue::Level(i) => (0, i as u64, row.color),
        XValue::Number(v) => (1, v.to_bits(), row.color),
    }
}

fn mark(x: XValue, y: f64, color: Option<usize>, group: String) -> Mark {
    Mark {
        x,
        x_offset: 0.0,
        x_end: None,
        y,
        ymin: None,
        ymax: None,
        color,
        group,
        width: 0.0,
        boxplot: None,
        violin: None,
    }
}
