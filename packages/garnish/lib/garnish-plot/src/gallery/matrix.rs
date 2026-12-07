//! Matrices: the correlation heatmap and correlogram of the chosen measures (Pearson's r over
//! pairwise-complete rows, `garnish-ops`'), and the 2-D density of two measures (binned counts).

use garnish_core::Table;

use crate::error::{PlotError, PlotResult};
use crate::scene::{Anchor, Scene, Shape};

use super::frame::Frame;
use super::{Chart, ChartKind, data};

/// At most this many measures fit a matrix with readable labels.
const MAX_COLUMNS: usize = 12;

/// The correlation matrix: squares shaded by |r| (heatmap, r written in each) or circles sized by
/// it (correlogram); positive in the palette's first colour, negative in its second. A pair with
/// fewer than three complete rows is left empty.
pub fn correlation(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let cols = data::columns(chart, table, 2, MAX_COLUMNS)?;
    let m = data::correlation_matrix(table, &cols)?;
    let k = cols.len();
    let mut f = Frame::new(chart);
    let longest = cols.iter().map(|c| c.chars().count()).max().unwrap_or(0) as f64;
    let left = 16.0 + longest * f.size * 0.56;
    let area = f.area(chart, left, 16.0, 120.0, 16.0 + f.size * 1.6);
    let side = (area.width() / k as f64).min(area.height() / k as f64);
    let (pos, neg) = (f.color(0), f.color(1));
    let circles = chart.kind == ChartKind::Correlogram;
    for (i, row) in m.iter().enumerate() {
        for (j, r) in row.iter().enumerate() {
            let (x, y) = (area.left + j as f64 * side, area.top + i as f64 * side);
            let grid = f.grid.clone();
            f.push(Shape::Rect {
                x,
                y,
                width: side,
                height: side,
                fill: "none".into(),
                opacity: 1.0,
                stroke: Some((grid, 1.0)),
            });
            let Some(r) = *r else { continue };
            let fill = if r >= 0.0 { pos.clone() } else { neg.clone() };
            if circles {
                f.push(Shape::Circle {
                    cx: x + side / 2.0,
                    cy: y + side / 2.0,
                    r: side * 0.45 * r.abs().sqrt(),
                    fill,
                    opacity: 0.9,
                });
            } else {
                f.push(Shape::Rect {
                    x: x + 1.0,
                    y: y + 1.0,
                    width: side - 2.0,
                    height: side - 2.0,
                    fill,
                    opacity: 0.1 + 0.85 * r.abs(),
                    stroke: None,
                });
                if side >= f.size * 2.6 {
                    f.text(
                        x + side / 2.0,
                        y + side / 2.0 + f.size * 0.35,
                        format!("{r:.2}").replace('-', "−"),
                        0.9,
                        Anchor::Middle,
                        false,
                    );
                }
            }
        }
        f.label(area.left - 6.0, area.top + (i as f64 + 0.5) * side + f.size * 0.35, cols[i].clone(), Anchor::End);
    }
    for (j, c) in cols.iter().enumerate() {
        let x = area.left + (j as f64 + 0.5) * side;
        let y = area.top + k as f64 * side + f.size + 4.0;
        f.push(Shape::Text {
            x,
            y,
            text: c.clone(),
            size: f.size,
            color: f.muted.clone(),
            anchor: Anchor::End,
            rotate: -35.0,
            bold: false,
        });
    }
    // The key: r from −1 to 1
    let kx = area.left + k as f64 * side + 24.0;
    for (n, r) in [1.0, 0.5, 0.0, -0.5, -1.0].into_iter().enumerate() {
        let y = area.top + n as f64 * f.size * 1.8;
        let fill = if r >= 0.0 { pos.clone() } else { neg.clone() };
        let s = f.size;
        f.push(Shape::Rect { x: kx, y, width: s, height: s, fill, opacity: 0.1 + 0.85 * f64::abs(r), stroke: None });
        f.label(kx + s + 6.0, y + s * 0.85, format!("r = {r}").replace('-', "−"), Anchor::Start);
    }
    Ok(f.finish())
}

/// The 2-D density of `x` and `y`: counts in `bins` × `bins` cells, shaded by count, on the two
/// measures' axes.
pub fn density_2d(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let (xc, yc) = (chart.need_x(table)?, chart.need_y(table)?);
    let (xs, ys) = (data::measure(table, xc)?, data::measure(table, yc)?);
    let pts: Vec<(f64, f64)> = xs.into_iter().zip(ys).filter_map(|(a, b)| Some((a?, b?))).collect();
    if pts.is_empty() {
        return Err(PlotError::Figure("no rows with both measures".into()));
    }
    let bins = chart.bins.clamp(4, 64);
    let (x0, x1) = data::range(pts.iter().map(|p| p.0));
    let (y0, y1) = data::range(pts.iter().map(|p| p.1));
    let mut counts = vec![vec![0usize; bins]; bins];
    let cell = |v: f64, lo: f64, hi: f64| {
        (((v - lo) / (hi - lo)) * bins as f64).floor().clamp(0.0, (bins - 1) as f64) as usize
    };
    for &(x, y) in &pts {
        counts[cell(y, y0, y1)][cell(x, x0, x1)] += 1;
    }
    let max = counts.iter().flatten().copied().max().unwrap_or(1).max(1) as f64;
    let mut f = Frame::new(chart);
    let area = f.area(chart, 72.0, 20.0, 24.0, 52.0);
    let sx = Frame::scale([x0, x1], false, (area.left, area.right));
    let sy = Frame::scale([y0, y1], false, (area.bottom, area.top));
    f.y_axis(area, &sy, &table.axis_label(yc));
    let col = f.color(0);
    let (wx, wy) = ((x1 - x0) / bins as f64, (y1 - y0) / bins as f64);
    for (r, row) in counts.iter().enumerate() {
        for (c, &n) in row.iter().enumerate() {
            if n == 0 {
                continue;
            }
            let (a, b) = (sx.map(x0 + c as f64 * wx), sx.map(x0 + (c + 1) as f64 * wx));
            let (top, bottom) = (sy.map(y0 + (r + 1) as f64 * wy), sy.map(y0 + r as f64 * wy));
            f.push(Shape::Rect {
                x: a,
                y: top,
                width: b - a,
                height: bottom - top,
                fill: col.clone(),
                opacity: 0.12 + 0.88 * n as f64 / max,
                stroke: None,
            });
        }
    }
    f.x_axis(area, &sx, &table.axis_label(xc));
    Ok(f.finish())
}
