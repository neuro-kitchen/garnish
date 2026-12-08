//! Distributions: density curves (one per group, overlaid), ridgelines (one row per group) and the
//! normal Q–Q plot.

use garnish_core::Table;
use garnish_ops::dist::z_quantile;
use kitchen_math::stats::describe::{bandwidth, density};

use crate::error::{PlotError, PlotResult};
use crate::scene::{Anchor, Scene, Shape};

use super::frame::Frame;
use super::{Chart, ChartKind, data};

/// Points along each density curve.
const POINTS: usize = 128;

/// Gaussian kernel densities of the measure per group (Silverman's bandwidth, R's `density()`
/// defaults): overlaid on a density axis, or as ridgelines, each row scaled to its own peak.
pub fn density(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let y = chart.need_y(table)?;
    let group = chart.group.as_deref().filter(|g| table.has(g));
    let mut groups = data::groups(table, y, group)?;
    groups.retain(|g| g.1.len() >= 2);
    if groups.is_empty() {
        return Err(PlotError::Figure("a density needs at least 2 values".into()));
    }
    let curves: Vec<(String, Vec<(f64, f64)>)> = groups
        .into_iter()
        .map(|(label, mut v)| {
            v.sort_by(f64::total_cmp);
            let bw = bandwidth::silverman(&v).max(1e-9);
            let (lo, hi) = density::support(&v, bw);
            (label, density::gaussian(&v, bw, lo, hi, POINTS))
        })
        .collect();
    let ridge = chart.kind == ChartKind::Ridgeline;
    let mut f = Frame::new(chart);
    let longest = curves.iter().map(|c| c.0.chars().count()).max().unwrap_or(0) as f64;
    let left = if ridge { 16.0 + longest * f.size * 0.56 } else { 64.0 };
    let right = if !ridge && curves.len() > 1 { 24.0 + 14.0 + longest * f.size * 0.56 } else { 24.0 };
    let area = f.area(chart, left, 20.0, right, 48.0);
    let x = Frame::scale(curves.iter().flat_map(|c| c.1.iter().map(|p| p.0)), false, (area.left, area.right));
    if ridge {
        let rows = curves.len() as f64;
        let row = area.height() / rows;
        // Each ridge rises above its baseline to 1.6 rows, overlapping the next one up
        for (i, (label, curve)) in curves.iter().enumerate().rev() {
            let base = area.top + row * (i as f64 + 1.0);
            let peak = curve.iter().map(|p| p.1).fold(0.0_f64, f64::max).max(1e-300);
            let mut pts: Vec<(f64, f64)> = vec![(x.map(curve[0].0), base)];
            pts.extend(curve.iter().map(|&(v, d)| (x.map(v), base - d / peak * row * 1.6)));
            pts.push((x.map(curve[curve.len() - 1].0), base));
            let col = f.color(i);
            f.push(Shape::Polygon { points: pts, fill: col, opacity: 0.6, stroke: Some((f.fg.clone(), 0.8)) });
            f.label(area.left - 8.0, base - 3.0, label.clone(), Anchor::End);
        }
        let axis = f.axis.clone();
        f.line(vec![(area.left, area.bottom), (area.right, area.bottom)], &axis, 1.0, 1.0);
        f.x_axis(area, &x, &table.axis_label(y));
    } else {
        let yscale = Frame::scale(curves.iter().flat_map(|c| c.1.iter().map(|p| p.1)), true, (area.bottom, area.top));
        f.y_axis(area, &yscale, "density");
        for (i, (_, curve)) in curves.iter().enumerate() {
            let mut pts: Vec<(f64, f64)> = vec![(x.map(curve[0].0), yscale.map(0.0))];
            pts.extend(curve.iter().map(|&(v, d)| (x.map(v), yscale.map(d))));
            pts.push((x.map(curve[curve.len() - 1].0), yscale.map(0.0)));
            let col = f.color(i);
            let lw = f.line_width;
            f.push(Shape::Polygon { points: pts, fill: col.clone(), opacity: 0.3, stroke: Some((col, lw)) });
        }
        f.x_axis(area, &x, &table.axis_label(y));
        if curves.len() > 1 {
            let labels: Vec<String> = curves.iter().map(|c| c.0.clone()).collect();
            f.legend(area.right + 14.0, area.top + f.size, &labels);
        }
    }
    Ok(f.finish())
}

/// The normal Q–Q plot of the measure: sample values against the standard normal's quantiles at
/// R's `ppoints` positions `(i − a) / (n + 1 − 2a)`, a = 3/8 up to 10 values and 1/2 above (what
/// `qqnorm` uses), with the line through the quartiles (R's `qqline`).
pub fn qq(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let y = chart.need_y(table)?;
    let mut v = data::finite(table, y)?;
    if v.len() < 3 {
        return Err(PlotError::Figure("a Q–Q plot needs at least 3 values".into()));
    }
    v.sort_by(f64::total_cmp);
    let n = v.len() as f64;
    let a = if v.len() <= 10 { 0.375 } else { 0.5 };
    let q: Vec<f64> = (0..v.len()).map(|i| z_quantile((i as f64 + 1.0 - a) / (n + 1.0 - 2.0 * a))).collect();
    // qqline: through the first and third quartiles of the sample and of the normal
    let (q1, q3) = (garnish_ops::describe::quantile_sorted(&v, 0.25), garnish_ops::describe::quantile_sorted(&v, 0.75));
    let (z1, z3) = (z_quantile(0.25), z_quantile(0.75));
    let slope = (q3 - q1) / (z3 - z1);
    let intercept = q1 - slope * z1;

    let mut f = Frame::new(chart);
    let area = f.area(chart, 72.0, 20.0, 24.0, 52.0);
    let xs = Frame::scale(q.iter().copied(), false, (area.left, area.right));
    let ys = Frame::scale(v.iter().copied(), false, (area.bottom, area.top));
    f.y_axis(area, &ys, &format!("sample quantiles of {}", table.axis_label(y)));
    let (a, b) = (xs.domain.0, xs.domain.1);
    let grid = f.axis.clone();
    // The line, clipped to the panel
    let clip = |z: f64| (intercept + slope * z).clamp(ys.domain.0.min(ys.domain.1), ys.domain.0.max(ys.domain.1));
    f.line(vec![(xs.map(a), ys.map(clip(a))), (xs.map(b), ys.map(clip(b)))], &grid, 1.2, 0.9);
    let (col, r) = (f.color(0), f.point_radius);
    for (z, s) in q.iter().zip(&v) {
        f.push(Shape::Circle { cx: xs.map(*z), cy: ys.map(*s), r, fill: col.clone(), opacity: 0.85 });
    }
    f.x_axis(area, &xs, "theoretical normal quantiles");
    Ok(f.finish())
}
