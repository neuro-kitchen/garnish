//! From figure and table to marks: each layer's stat (identity, summary, bins, box plot), then its
//! position (dodge, jitter). The result is data, not pixels: [`Built::layer_table`] gives any
//! layer's computed values back as a table (ggplot's `layer_data`), so the numbers behind a figure
//! can always be extracted, and the statistics are `garnish-ops`' own, the same as the analysis'.

use std::collections::BTreeMap;

use garnish_core::{ColumnData, Table};
use garnish_ops::describe::{Describe, quantile_sorted, summarize};

use crate::error::{PlotError, PlotResult};
use crate::spec::{Aes, Facet, Figure, Geom, Interval, Layer, Position, Stat, Style};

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
    Mark { x, x_offset: 0.0, x_end: None, y, ymin: None, ymax: None, color, group, width: 0.0, boxplot: None, violin: None }
}

fn build_layer(
    layer: &Layer,
    aes: &Aes,
    table: &Table,
    x: &XKind,
    colors: &[String],
    mask: Option<&[bool]>,
) -> PlotResult<BuiltLayer> {
    let rows = rows(aes, table, x, colors, mask)?;
    let mut marks = match layer.effective_stat() {
        Stat::Identity => rows
            .into_iter()
            .filter_map(|r| {
                let y = r.y?;
                Some(Mark { ymin: r.ymin, ymax: r.ymax, ..mark(r.x, y, r.color, r.group) })
            })
            .collect(),
        Stat::Summary { interval } => {
            let mut groups: BTreeMap<(i64, u64, Option<usize>), (XValue, Option<usize>, String, Vec<f64>)> =
                BTreeMap::new();
            for r in rows {
                let entry = groups.entry(key(&r)).or_insert_with(|| (r.x, r.color, r.group.clone(), Vec::new()));
                if let Some(y) = r.y {
                    entry.3.push(y);
                }
            }
            let mut marks = Vec::new();
            for (_, (xv, color, group, values)) in groups {
                if values.is_empty() {
                    continue;
                }
                let s = summarize(&values, 0, Describe::default())?;
                let half = match interval {
                    Interval::MeanSem => s.sem,
                    Interval::MeanSd => s.sd,
                    Interval::MeanCi => s.mean - s.ci_low,
                };
                // One value: no interval to draw
                let half = if half.is_finite() { half } else { 0.0 };
                marks.push(Mark {
                    ymin: Some(s.mean - half),
                    ymax: Some(s.mean + half),
                    ..mark(xv, s.mean, color, group)
                });
            }
            marks
        }
        Stat::Bin { bins } => {
            let values: Vec<(f64, Option<usize>)> = rows
                .iter()
                .filter_map(|r| if let XValue::Number(v) = r.x { Some((v, r.color)) } else { None })
                .collect();
            if values.is_empty() {
                return Err(PlotError::Figure(format!("a histogram needs a numeric x ({:?})", aes.x)));
            }
            let lo = values.iter().map(|v| v.0).fold(f64::INFINITY, f64::min);
            let hi = values.iter().map(|v| v.0).fold(f64::NEG_INFINITY, f64::max);
            let width = if hi > lo { (hi - lo) / bins as f64 } else { 1.0 };
            let mut counts: BTreeMap<(Option<usize>, usize), usize> = BTreeMap::new();
            for (v, color) in &values {
                let bin = (((v - lo) / width) as usize).min(bins - 1);
                *counts.entry((*color, bin)).or_default() += 1;
            }
            counts
                .into_iter()
                .map(|((color, bin), count)| {
                    let start = lo + bin as f64 * width;
                    Mark {
                        x_end: Some(start + width),
                        ..mark(XValue::Number(start), count as f64, color, String::new())
                    }
                })
                .collect()
        }
        Stat::BoxPlot => {
            let mut groups: BTreeMap<(i64, u64, Option<usize>), (XValue, Option<usize>, Vec<f64>)> = BTreeMap::new();
            for r in rows {
                let entry = groups.entry(key(&r)).or_insert_with(|| (r.x, r.color, Vec::new()));
                if let Some(y) = r.y {
                    entry.2.push(y);
                }
            }
            let mut marks = Vec::new();
            for (_, (xv, color, mut values)) in groups {
                if values.is_empty() {
                    continue;
                }
                values.sort_by(f64::total_cmp);
                let (q1, median, q3) =
                    (quantile_sorted(&values, 0.25), quantile_sorted(&values, 0.5), quantile_sorted(&values, 0.75));
                let reach = 1.5 * (q3 - q1);
                let inside: Vec<f64> =
                    values.iter().copied().filter(|v| *v >= q1 - reach && *v <= q3 + reach).collect();
                let boxplot = BoxStats {
                    lower: inside.first().copied().unwrap_or(q1),
                    q1,
                    median,
                    q3,
                    upper: inside.last().copied().unwrap_or(q3),
                    outliers: values.iter().copied().filter(|v| *v < q1 - reach || *v > q3 + reach).collect(),
                };
                marks.push(Mark { boxplot: Some(boxplot), ..mark(xv, median, color, String::new()) });
            }
            marks
        }
        Stat::Density { points } => {
            let mut groups: BTreeMap<(i64, u64, Option<usize>), (XValue, Option<usize>, Vec<f64>)> = BTreeMap::new();
            for r in rows {
                let entry = groups.entry(key(&r)).or_insert_with(|| (r.x, r.color, Vec::new()));
                if let Some(y) = r.y {
                    entry.2.push(y);
                }
            }
            let n_pts = points.max(8);
            let mut marks = Vec::new();
            for (_, (xv, color, mut values)) in groups {
                if values.is_empty() {
                    continue;
                }
                values.sort_by(f64::total_cmp);
                let median = quantile_sorted(&values, 0.5);
                let lo = values[0];
                let hi = values[values.len() - 1];
                let n = values.len() as f64;
                let mean_v = values.iter().sum::<f64>() / n;
                let sd = if values.len() > 1 {
                    (values.iter().map(|v| (v - mean_v).powi(2)).sum::<f64>() / (n - 1.0)).sqrt()
                } else {
                    0.0
                };
                // Silverman's rule of thumb bandwidth
                let bw = (1.06 * sd * n.powf(-0.2)).max((hi - lo) * 0.05).max(1e-6);
                let span_lo = lo;
                let span_hi = if hi > lo { hi } else { lo + 1.0 };
                let step = (span_hi - span_lo) / (n_pts - 1) as f64;
                let mut raw: Vec<(f64, f64)> = (0..n_pts)
                    .map(|i| {
                        let yv = span_lo + i as f64 * step;
                        let dens: f64 = values
                            .iter()
                            .map(|&v| (-0.5 * ((yv - v) / bw).powi(2)).exp())
                            .sum::<f64>();
                        (yv, dens)
                    })
                    .collect();
                let peak = raw.iter().map(|(_, d)| *d).fold(0.0_f64, f64::max).max(1e-12);
                for (_, d) in &mut raw {
                    *d /= peak;
                }
                marks.push(Mark {
                    ymin: Some(span_lo),
                    ymax: Some(span_hi),
                    violin: Some(ViolinStats { samples: raw, median }),
                    ..mark(xv, median, color, String::new())
                });
            }
            marks
        }
    };
    // Widths, then the position
    let base_width = layer.style.width.unwrap_or(match layer.geom {
        Geom::Bar | Geom::BoxPlot | Geom::Violin => 0.7,
        Geom::ErrorBar => 0.25,
        _ => 0.0,
    });
    for m in &mut marks {
        m.width = base_width;
    }
    let dodges = matches!(layer.geom, Geom::Bar | Geom::ErrorBar | Geom::BoxPlot | Geom::Violin)
        && aes.color.is_some()
        && aes.color != aes.x
        && matches!(x, XKind::Discrete(_));
    let position = layer.position.unwrap_or(if dodges { Position::Dodge { width: 0.8 } } else { Position::Identity });
    match position {
        Position::Identity => {}
        Position::Dodge { width } => {
            let k = colors.len().max(1) as f64;
            for m in &mut marks {
                let i = m.color.unwrap_or(0) as f64;
                m.x_offset += -width / 2.0 + width / k * (i + 0.5);
                m.width = (m.width / k).max(0.0).min(width / k);
            }
        }
        Position::Jitter { width, height, seed } => {
            let mut random = Jitter(seed);
            for m in &mut marks {
                m.x_offset += random.next() * width;
                if height > 0.0 {
                    m.y += random.next() * height;
                }
            }
        }
    }
    Ok(BuiltLayer { geom: layer.geom, marks, style: layer.style.clone() })
}

impl Built {
    /// Layer `index`'s computed data as a table: `x`, `x_offset`, `x_end`, `y`, `ymin`, `ymax`,
    /// `color`, `group`, and for box plots `lower`, `q1`, `median`, `q3`, `upper`, `outliers`.
    pub fn layer_table(&self, index: usize) -> PlotResult<Table> {
        let layer = self.layers.get(index).ok_or_else(|| PlotError::Figure(format!("no layer {index}")))?;
        let nan = |v: Option<f64>| v.unwrap_or(f64::NAN);
        let x = match &self.x {
            XKind::Discrete(levels) => ColumnData::Text(
                layer
                    .marks
                    .iter()
                    .map(|m| if let XValue::Level(i) = m.x { levels[i].clone() } else { String::new() })
                    .collect(),
            ),
            XKind::Continuous => ColumnData::F64(
                layer.marks.iter().map(|m| if let XValue::Number(v) = m.x { v } else { f64::NAN }).collect(),
            ),
        };
        let numbers = |f: &dyn Fn(&Mark) -> f64| ColumnData::F64(layer.marks.iter().map(f).collect());
        let mut columns = vec![
            ("x", x),
            ("x_offset", numbers(&|m| m.x_offset)),
            ("x_end", numbers(&|m| nan(m.x_end))),
            ("y", numbers(&|m| m.y)),
            ("ymin", numbers(&|m| nan(m.ymin))),
            ("ymax", numbers(&|m| nan(m.ymax))),
            (
                "color",
                ColumnData::Text(
                    layer.marks.iter().map(|m| m.color.map(|c| self.colors[c].clone()).unwrap_or_default()).collect(),
                ),
            ),
            ("group", ColumnData::Text(layer.marks.iter().map(|m| m.group.clone()).collect())),
        ];
        if layer.geom == Geom::BoxPlot {
            let stat = |f: &dyn Fn(&BoxStats) -> f64| {
                ColumnData::F64(layer.marks.iter().map(|m| m.boxplot.as_ref().map(f).unwrap_or(f64::NAN)).collect())
            };
            columns.push(("lower", stat(&|b| b.lower)));
            columns.push(("q1", stat(&|b| b.q1)));
            columns.push(("median", stat(&|b| b.median)));
            columns.push(("q3", stat(&|b| b.q3)));
            columns.push(("upper", stat(&|b| b.upper)));
            columns.push((
                "outliers",
                ColumnData::Text(
                    layer
                        .marks
                        .iter()
                        .map(|m| {
                            m.boxplot
                                .as_ref()
                                .map(|b| b.outliers.iter().map(f64::to_string).collect::<Vec<_>>().join(", "))
                                .unwrap_or_default()
                        })
                        .collect(),
                ),
            ));
        }
        Ok(Table::from_columns(columns)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::builder::*;

    fn data() -> Table {
        Table::from_columns(vec![
            ("condition", ColumnData::Text(["wt", "wt", "wt", "ko", "ko", "ko"].map(String::from).to_vec())),
            ("rate", ColumnData::F64(vec![1.0, 2.0, 3.0, 4.0, 6.0, 8.0])),
        ])
        .unwrap()
    }

    #[test]
    fn summaries_are_the_analysis_own_numbers() {
        let fig = figure().aes(aes().x("condition").y("rate")) + geom_bar() + geom_errorbar();
        let built = build(&fig, &data()).unwrap();
        assert_eq!(built.x, XKind::Discrete(vec!["wt".into(), "ko".into()]));
        let bars = built.layer_table(0).unwrap();
        assert_eq!(bars.values("y").unwrap(), [Some(2.0), Some(6.0)]);
        // SEM of 1, 2, 3 is 1 / √3
        let low = bars.values("ymin").unwrap()[0].unwrap();
        assert!((low - (2.0 - 1.0 / 3f64.sqrt())).abs() < 1e-12);
        assert!(built.y_zero);
    }

    #[test]
    fn jitter_is_the_same_every_time_and_boxes_have_five_numbers() {
        let fig = figure().aes(aes().x("condition").y("rate")) + geom_point().position(jitter(0.3)) + geom_boxplot();
        let (a, b) = (build(&fig, &data()).unwrap(), build(&fig, &data()).unwrap());
        assert_eq!(a.layers[0].marks, b.layers[0].marks);
        assert!(a.layers[0].marks.iter().all(|m| m.x_offset.abs() <= 0.15));
        let boxes = a.layer_table(1).unwrap();
        assert_eq!(boxes.values("median").unwrap(), [Some(2.0), Some(6.0)]);
    }

    #[test]
    fn histograms_count_into_bins() {
        let fig = figure() + geom_histogram(2).aes(aes().x("rate"));
        let built = build(&fig, &data()).unwrap();
        let counts: f64 = built.layers[0].marks.iter().map(|m| m.y).sum();
        assert_eq!(counts, 6.0);
        assert_eq!(built.y_title, "count");
    }
}
