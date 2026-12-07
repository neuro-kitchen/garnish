//! Rankings and profiles: lollipop, circular bar, radar, parallel coordinates, grouped or stacked
//! bars, and the word cloud.

use std::f64::consts::PI;

use garnish_core::Table;

use crate::error::{PlotError, PlotResult};
use crate::scene::{Anchor, Scene, Shape, text_width};

use super::Chart;
use super::data::{self, Total};
use super::frame::Frame;

/// Each group's mean of the measure (or its count), largest first, as stems from zero along a
/// value axis.
pub fn lollipop(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let mut t = data::totals(chart, table, Total::Mean)?;
    t.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mut f = Frame::new(chart);
    let longest = t.iter().map(|g| g.0.chars().count()).max().unwrap_or(0) as f64;
    let area = f.area(chart, 16.0 + longest * f.size * 0.56, 16.0, 28.0, 52.0);
    let x = Frame::scale(t.iter().map(|g| g.1), true, (area.left, area.right));
    let step = area.height() / t.len() as f64;
    let zero = x.map(0.0);
    let (lw, r) = (f.line_width * 1.4, f.point_radius * 1.8);
    for (i, (label, v)) in t.iter().enumerate() {
        let cy = area.top + (i as f64 + 0.5) * step;
        let col = f.color(0);
        f.line(vec![(zero, cy), (x.map(*v), cy)], &col, lw, 0.9);
        f.push(Shape::Circle { cx: x.map(*v), cy, r, fill: col, opacity: 1.0 });
        f.label(area.left - 8.0, cy + f.size * 0.35, label.clone(), Anchor::End);
    }
    f.x_axis(area, &x, &value_title(chart, table, "mean"));
    Ok(f.finish())
}

/// Each group's mean (or count) as a bar around a circle, its length from the inner radius.
pub fn circular_bar(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let t = data::totals(chart, table, Total::Mean)?;
    if t.iter().any(|g| g.1 < 0.0) {
        return Err(PlotError::Figure("a circular bar's lengths cannot be negative".into()));
    }
    let max = t.iter().map(|g| g.1).fold(0.0_f64, f64::max).max(1e-300);
    let mut f = Frame::new(chart);
    let area = f.area(chart, 16.0, 16.0, 16.0, 16.0);
    let (cx, cy) = area.center();
    let r_out = area.width().min(area.height()) / 2.0 - f.size * 2.0;
    let r_in = r_out * 0.3;
    let n = t.len() as f64;
    for (i, (label, v)) in t.iter().enumerate() {
        let (a0, a1) = (-PI / 2.0 + 2.0 * PI * (i as f64 + 0.08) / n, -PI / 2.0 + 2.0 * PI * (i as f64 + 0.92) / n);
        let r = r_in + v / max * (r_out - r_in);
        let mut pts: Vec<(f64, f64)> = arc(cx, cy, r, a0, a1, 12);
        pts.extend(arc(cx, cy, r_in, a1, a0, 12));
        let fill = f.color(i);
        f.push(Shape::Polygon { points: pts, fill, opacity: 0.85, stroke: None });
        let am = (a0 + a1) / 2.0;
        let lr = r + f.size;
        let anchor = if am.cos() > 0.2 {
            Anchor::Start
        } else if am.cos() < -0.2 {
            Anchor::End
        } else {
            Anchor::Middle
        };
        f.label(cx + am.cos() * lr, cy + am.sin() * lr + f.size * 0.35, label.clone(), anchor);
    }
    Ok(f.finish())
}

/// A profile of the chosen measures: each spoke a measure scaled from its minimum (centre) to its
/// maximum (rim) over all rows, one polygon of means per group.
pub fn radar(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let cols = data::columns(chart, table, 3, 12)?;
    let group = chart.group.as_deref().filter(|g| table.has(g));
    let mut f = Frame::new(chart);
    let area = f.area(chart, 16.0, 16.0, if group.is_some() { 140.0 } else { 16.0 }, 16.0);
    let (cx, cy) = area.center();
    let rad = area.width().min(area.height()) / 2.0 - f.size * 2.0;
    let k = cols.len();
    let angle = |i: usize| -PI / 2.0 + 2.0 * PI * i as f64 / k as f64;
    let grid = f.grid.clone();
    for ring in [0.25, 0.5, 0.75, 1.0] {
        let pts: Vec<(f64, f64)> =
            (0..=k).map(|i| (cx + angle(i % k).cos() * rad * ring, cy + angle(i % k).sin() * rad * ring)).collect();
        f.line(pts, &grid, 1.0, 1.0);
    }
    // Per measure: each group's mean, scaled by the measure's range
    let mut levels: Vec<String> = Vec::new();
    let mut profile: Vec<Vec<f64>> = Vec::new();
    for (i, c) in cols.iter().enumerate() {
        let (lo, hi) = data::range(data::finite(table, c)?);
        let a = angle(i);
        f.line(vec![(cx, cy), (cx + a.cos() * rad, cy + a.sin() * rad)], &grid, 1.0, 1.0);
        let anchor = if a.cos() > 0.2 {
            Anchor::Start
        } else if a.cos() < -0.2 {
            Anchor::End
        } else {
            Anchor::Middle
        };
        f.label(cx + a.cos() * (rad + 8.0), cy + a.sin() * (rad + 8.0) + f.size * 0.35, c.clone(), anchor);
        for (level, v) in data::groups(table, c, group)? {
            let mean = v.iter().sum::<f64>() / v.len() as f64;
            let gi = match levels.iter().position(|l| *l == level) {
                Some(p) => p,
                None => {
                    levels.push(level);
                    profile.push(vec![f64::NAN; k]);
                    levels.len() - 1
                }
            };
            profile[gi][i] = (mean - lo) / (hi - lo);
        }
    }
    for (gi, p) in profile.iter().enumerate() {
        let pts: Vec<(f64, f64)> = p
            .iter()
            .enumerate()
            .filter(|(_, r)| r.is_finite())
            .map(|(i, r)| (cx + angle(i).cos() * rad * r, cy + angle(i).sin() * rad * r))
            .collect();
        let col = f.color(gi);
        let lw = f.line_width;
        f.push(Shape::Polygon { points: pts, fill: col.clone(), opacity: 0.22, stroke: Some((col, lw)) });
    }
    if group.is_some() {
        f.legend(area.right + 16.0, area.top + f.size, &levels);
    }
    Ok(f.finish())
}

/// Parallel coordinates: every row a line across the chosen measures, each axis from its minimum
/// (bottom) to its maximum (top), coloured by group.
pub fn parallel(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let cols = data::columns(chart, table, 2, 16)?;
    let series: Vec<Vec<Option<f64>>> = cols.iter().map(|c| data::measure(table, c)).collect::<PlotResult<_>>()?;
    let bounds: Vec<(f64, f64)> = series.iter().map(|s| data::range(s.iter().flatten().copied())).collect();
    let group = chart.group.as_deref().filter(|g| table.has(g));
    let labels = match group {
        Some(g) => table.labels(g)?,
        None => vec![String::new(); table.height()],
    };
    let mut levels: Vec<String> = Vec::new();
    let mut f = Frame::new(chart);
    let area = f.area(chart, 48.0, 16.0 + f.size, if group.is_some() { 140.0 } else { 48.0 }, 40.0);
    let k = cols.len();
    let ax = |c: usize| area.left + c as f64 * area.width() / (k - 1) as f64;
    let rows = table.height();
    // Fainter lines the more there are, so dense regions read as dense
    let opacity = (40.0 / rows.max(1) as f64).clamp(0.06, 0.7);
    for r in 0..rows {
        let ci = if group.is_some() {
            match levels.iter().position(|l| *l == labels[r]) {
                Some(p) => p,
                None => {
                    levels.push(labels[r].clone());
                    levels.len() - 1
                }
            }
        } else {
            0
        };
        let pts: Vec<(f64, f64)> = (0..k)
            .filter_map(|c| {
                let v = series[c][r]?;
                let (lo, hi) = bounds[c];
                Some((ax(c), area.bottom - (v - lo) / (hi - lo) * area.height()))
            })
            .collect();
        if pts.len() >= 2 {
            let col = f.color(ci);
            f.line(pts, &col, 1.0, opacity);
        }
    }
    let axis = f.axis.clone();
    for (c, name) in cols.iter().enumerate() {
        let x = ax(c);
        f.line(vec![(x, area.top), (x, area.bottom)], &axis, 1.2, 1.0);
        let (lo, hi) = bounds[c];
        let (tlo, thi) = (f.format(lo, &trim(lo)), f.format(hi, &trim(hi)));
        f.label(x, area.top - 4.0, thi, Anchor::Middle);
        f.label(x, area.bottom + f.size + 2.0, tlo, Anchor::Middle);
        f.text(x, area.bottom + 2.0 * f.size + 10.0, name.clone(), 1.0, Anchor::Middle, false);
    }
    if group.is_some() {
        f.legend(area.right + 16.0, area.top + f.size, &levels);
    }
    Ok(f.finish())
}

/// The mean of each chosen measure per group, as bars side by side or stacked.
pub fn grouped_bars(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let cols = data::columns(chart, table, 1, 8)?;
    let group = chart.need_group(table)?;
    let mut levels: Vec<String> = Vec::new();
    let mut means: Vec<Vec<f64>> = Vec::new(); // [column][level]
    for c in &cols {
        let mut row = vec![0.0; levels.len()];
        for (level, v) in data::groups(table, c, Some(group))? {
            let m = v.iter().sum::<f64>() / v.len() as f64;
            match levels.iter().position(|l| *l == level) {
                Some(p) => row[p] = m,
                None => {
                    levels.push(level);
                    row.push(m);
                }
            }
        }
        means.push(row);
    }
    for row in &mut means {
        row.resize(levels.len(), 0.0);
    }
    if chart.stacked && means.iter().flatten().any(|m| *m < 0.0) {
        return Err(PlotError::Figure("stacked bars cannot have negative means: draw them grouped".into()));
    }
    let tops: Vec<f64> = if chart.stacked {
        (0..levels.len()).map(|l| means.iter().map(|r| r[l]).sum()).collect()
    } else {
        means.iter().flatten().copied().collect()
    };
    let mut f = Frame::new(chart);
    let area = f.area(chart, 72.0, 16.0, 140.0, 52.0);
    let y = Frame::scale(tops, true, (area.bottom, area.top));
    f.y_axis(area, &y, "mean");
    let slot = area.width() / levels.len() as f64;
    let zero = y.map(0.0);
    for (l, level) in levels.iter().enumerate() {
        let x0 = area.left + l as f64 * slot;
        let mut acc = 0.0;
        for (c, row) in means.iter().enumerate() {
            let v = row[l];
            let fill = f.color(c);
            let (x, w, top, bottom) = if chart.stacked {
                let (a, b) = (acc, acc + v);
                acc = b;
                (x0 + slot * 0.2, slot * 0.6, y.map(b), y.map(a))
            } else {
                let w = slot * 0.8 / cols.len() as f64;
                (x0 + slot * 0.1 + c as f64 * w, w * 0.92, y.map(v.max(0.0)), y.map(v.min(0.0)))
            };
            f.push(Shape::Rect {
                x,
                y: top,
                width: w,
                height: (bottom - top).max(0.0),
                fill,
                opacity: 0.88,
                stroke: None,
            });
        }
        f.label(x0 + slot / 2.0, area.bottom + f.size + 6.0, level.clone(), Anchor::Middle);
    }
    let axis = f.axis.clone();
    f.line(vec![(area.left, zero), (area.right, zero)], &axis, 1.0, 1.0);
    f.label((area.left + area.right) / 2.0, area.bottom + 2.0 * f.size + 14.0, table.axis_label(group), Anchor::Middle);
    f.legend(area.right + 16.0, area.top + f.size, &cols);
    Ok(f.finish())
}

/// Each group's label sized by its total of the measure (or its count), placed along a spiral
/// from the centre where it overlaps no word already placed.
pub fn wordcloud(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let mut t = data::shares(chart, table)?;
    t.sort_by(|a, b| b.1.total_cmp(&a.1));
    t.truncate(150);
    let max = t[0].1;
    let mut f = Frame::new(chart);
    let area = f.area(chart, 8.0, 8.0, 8.0, 8.0);
    let (cx, cy) = area.center();
    let mut placed: Vec<(f64, f64, f64, f64)> = Vec::new(); // left, top, right, bottom
    let overlaps = |b: &(f64, f64, f64, f64), placed: &[(f64, f64, f64, f64)]| {
        placed.iter().any(|p| b.0 < p.2 && b.2 > p.0 && b.1 < p.3 && b.3 > p.1)
    };
    for (i, (word, v)) in t.iter().enumerate() {
        // Font size by the square root of the weight: area follows the value
        let size = f.size * (1.0 + 3.0 * (v / max).sqrt());
        let (w, h) = (text_width(word, size), size);
        let mut spot = None;
        for step in 0..4000 {
            let a = step as f64 * 0.35;
            let r = 1.5 * a;
            let (x, y) = (cx + r * a.cos() * 1.6, cy + r * a.sin());
            let b = (x - w / 2.0, y - h * 0.8, x + w / 2.0, y + h * 0.2);
            if b.0 < area.left || b.2 > area.right || b.1 < area.top || b.3 > area.bottom {
                continue;
            }
            if !overlaps(&b, &placed) {
                spot = Some((x, y, b));
                break;
            }
        }
        // A word with no room left is left out
        let Some((x, y, b)) = spot else { continue };
        placed.push(b);
        let color = f.color(i);
        f.push(Shape::Text { x, y, text: word.clone(), size, color, anchor: Anchor::Middle, rotate: 0.0, bold: true });
    }
    Ok(f.finish())
}

/// Points along a circular arc from angle `a0` to `a1`.
pub(crate) fn arc(cx: f64, cy: f64, r: f64, a0: f64, a1: f64, segments: usize) -> Vec<(f64, f64)> {
    (0..=segments)
        .map(|s| a0 + (a1 - a0) * s as f64 / segments as f64)
        .map(|a| (cx + a.cos() * r, cy + a.sin() * r))
        .collect()
}

/// The value axis' title: the statistic of the measure, or `count`.
fn value_title(chart: &Chart, table: &Table, stat: &str) -> String {
    match chart.y.as_deref().filter(|y| table.has(y)) {
        Some(y) => format!("{stat} of {}", table.axis_label(y)),
        None => "count".into(),
    }
}

/// A number with up to three significant decimals.
fn trim(v: f64) -> String {
    let s = format!("{v:.3}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.replace('-', "−")
}
