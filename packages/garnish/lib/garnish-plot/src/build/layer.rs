//! One layer's marks: its rows through its stat (identity, summary, bins, box, violin) and its
//! position (dodge, jitter).

use kitchen_math::stats::describe::{bandwidth, density};

use super::*;

pub(super) fn build_layer(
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
                // Silverman's bandwidth (R's bw.nrd0), trimmed to the data's range (ggplot's
                // `trim = TRUE`)
                let bw = bandwidth::silverman(&values).max(1e-6);
                let span_lo = lo;
                let span_hi = if hi > lo { hi } else { lo + 1.0 };
                let mut raw = density::gaussian(&values, bw, span_lo, span_hi, n_pts);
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
