//! Parts of a whole: pie, doughnut, treemap, waffle and circular packing. A part is a group's sum
//! of the measure, or its row count without one; parts cannot be negative.

use std::f64::consts::PI;

use garnish_core::Table;

use crate::error::PlotResult;
use crate::scene::{Anchor, Scene, Shape, text_width};

use super::frame::Frame;
use super::ranking::arc;
use super::{Chart, ChartKind, data};

/// Wedges in proportion to the parts (a ring for a doughnut), the legend with each part's share.
pub fn pie(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let t = data::shares(chart, table)?;
    let total: f64 = t.iter().map(|g| g.1).sum();
    let mut f = Frame::new(chart);
    let area = f.area(chart, 16.0, 16.0, 200.0, 16.0);
    let (cx, cy) = area.center();
    let r_out = area.width().min(area.height()) / 2.0;
    let r_in = if chart.kind == ChartKind::Doughnut { r_out * 0.55 } else { 0.0 };
    let mut a = -PI / 2.0;
    let mut labels = Vec::new();
    for (i, (label, v)) in t.iter().enumerate() {
        let sweep = 2.0 * PI * v / total;
        let segments = ((sweep / (2.0 * PI)) * 96.0).ceil().max(2.0) as usize;
        let mut pts = arc(cx, cy, r_out, a, a + sweep, segments);
        if r_in > 0.0 {
            pts.extend(arc(cx, cy, r_in, a + sweep, a, segments));
        } else {
            pts.push((cx, cy));
        }
        let fill = f.color(i);
        let bg = f.scene.background.clone();
        f.push(Shape::Polygon { points: pts, fill, opacity: 0.9, stroke: Some((bg, 1.0)) });
        labels.push(format!("{label} ({:.1} %)", 100.0 * v / total));
        a += sweep;
    }
    f.legend(area.right + 24.0, area.top + f.size, &labels);
    Ok(f.finish())
}

/// Rectangles in proportion to the parts, laid out by the squarified algorithm (Bruls, Huizing &
/// van Wijk 2000), so they stay close to squares; each labelled where its label fits.
pub fn treemap(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let mut t = data::shares(chart, table)?;
    t.sort_by(|a, b| b.1.total_cmp(&a.1));
    let total: f64 = t.iter().map(|g| g.1).sum();
    let mut f = Frame::new(chart);
    let area = f.area(chart, 12.0, 12.0, 12.0, 12.0);
    let scale = area.width() * area.height() / total;
    let sizes: Vec<f64> = t.iter().map(|g| g.1 * scale).collect();
    let rects = squarify(&sizes, Rect { x: area.left, y: area.top, w: area.width(), h: area.height() });
    let bg = f.scene.background.clone();
    for (i, (r, (label, v))) in rects.iter().zip(&t).enumerate() {
        let fill = f.color(i);
        f.push(Shape::Rect {
            x: r.x,
            y: r.y,
            width: r.w,
            height: r.h,
            fill,
            opacity: 0.85,
            stroke: Some((bg.clone(), 2.0)),
        });
        if text_width(label, f.size) + 12.0 < r.w && f.size * 2.8 < r.h {
            f.text(r.x + 6.0, r.y + f.size + 4.0, label.clone(), 1.0, Anchor::Start, true);
            f.text(
                r.x + 6.0,
                r.y + 2.0 * f.size + 8.0,
                format!("{:.1} %", 100.0 * v / total),
                0.9,
                Anchor::Start,
                false,
            );
        }
    }
    Ok(f.finish())
}

/// A rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// `sizes` (areas, largest first, summing to the rectangle's area) as rectangles filling `r`.
pub fn squarify(sizes: &[f64], mut r: Rect) -> Vec<Rect> {
    // The worst aspect ratio of a row laid along a side of length `side`
    let worst = |row: &[f64], side: f64| {
        let s: f64 = row.iter().sum();
        let (mx, mn) = row.iter().fold((0.0_f64, f64::INFINITY), |(a, b), &v| (a.max(v), b.min(v)));
        (side * side * mx / (s * s)).max(s * s / (side * side * mn))
    };
    let mut out = Vec::with_capacity(sizes.len());
    let mut i = 0;
    while i < sizes.len() {
        let side = r.w.min(r.h);
        let mut end = i + 1;
        let mut best = worst(&sizes[i..end], side);
        while end < sizes.len() {
            let next = worst(&sizes[i..end + 1], side);
            if next > best {
                break;
            }
            best = next;
            end += 1;
        }
        let row = &sizes[i..end];
        let sum: f64 = row.iter().sum();
        if r.w >= r.h {
            // A column at the left
            let w = sum / r.h;
            let mut y = r.y;
            for s in row {
                let h = s / w;
                out.push(Rect { x: r.x, y, w, h });
                y += h;
            }
            r.x += w;
            r.w -= w;
        } else {
            // A row along the top
            let h = sum / r.w;
            let mut x = r.x;
            for s in row {
                let w = s / h;
                out.push(Rect { x, y: r.y, w, h });
                x += w;
            }
            r.y += h;
            r.h -= h;
        }
        i = end;
    }
    out
}

/// A 10 × 10 grid, each cell one percent; the percentages rounded by largest remainder so the cells
/// add up to 100.
pub fn waffle(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let t = data::shares(chart, table)?;
    let cells = percent_cells(&t.iter().map(|g| g.1).collect::<Vec<_>>());
    let mut f = Frame::new(chart);
    let area = f.area(chart, 16.0, 16.0, 220.0, 16.0);
    let side = area.width().min(area.height()) / 10.0;
    let mut k = 0;
    for (gi, &n) in cells.iter().enumerate() {
        for _ in 0..n {
            let (row, col) = (k / 10, k % 10);
            let fill = f.color(gi);
            f.push(Shape::Rect {
                x: area.left + col as f64 * side,
                y: area.top + (9 - row) as f64 * side,
                width: side * 0.88,
                height: side * 0.88,
                fill,
                opacity: 0.9,
                stroke: None,
            });
            k += 1;
        }
    }
    let labels: Vec<String> = t.iter().zip(&cells).map(|((l, _), n)| format!("{l} ({n} %)")).collect();
    f.legend(area.left + 10.0 * side + 24.0, area.top + f.size, &labels);
    Ok(f.finish())
}

/// Whole percentages of `parts` that add up to 100 (Hamilton's largest-remainder method).
pub fn percent_cells(parts: &[f64]) -> Vec<usize> {
    let total: f64 = parts.iter().sum();
    let exact: Vec<f64> = parts.iter().map(|v| 100.0 * v / total).collect();
    let mut cells: Vec<usize> = exact.iter().map(|e| e.floor() as usize).collect();
    let mut order: Vec<usize> = (0..parts.len()).collect();
    order.sort_by(|&a, &b| (exact[b] - exact[b].floor()).total_cmp(&(exact[a] - exact[a].floor())));
    let short = 100usize.saturating_sub(cells.iter().sum());
    for &i in order.iter().take(short) {
        cells[i] += 1;
    }
    cells
}

/// Circles with areas in proportion to the parts, largest first, each placed as near the centre as
/// it can be without overlapping those already placed; the whole fitted to the plot.
pub fn packing(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let mut t = data::shares(chart, table)?;
    t.sort_by(|a, b| b.1.total_cmp(&a.1));
    let circles = pack(&t.iter().map(|g| g.1.sqrt()).collect::<Vec<_>>());
    let mut f = Frame::new(chart);
    let area = f.area(chart, 12.0, 12.0, 12.0, 12.0);
    let (x0, y0, x1, y1) =
        circles.iter().fold((f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY), |b, c| {
            (b.0.min(c.0 - c.2), b.1.min(c.1 - c.2), b.2.max(c.0 + c.2), b.3.max(c.1 + c.2))
        });
    let s = (area.width() / (x1 - x0)).min(area.height() / (y1 - y0));
    let (cx, cy) = area.center();
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    for (i, ((x, y, r), (label, _))) in circles.iter().zip(&t).enumerate() {
        let (px, py, pr) = (cx + (x - mx) * s, cy + (y - my) * s, r * s);
        let fill = f.color(i);
        f.push(Shape::Circle { cx: px, cy: py, r: pr, fill, opacity: 0.8 });
        if text_width(label, f.size) < pr * 1.8 {
            f.text(px, py + f.size * 0.35, label.clone(), 1.0, Anchor::Middle, true);
        }
    }
    Ok(f.finish())
}

/// Circles of `radii` (largest first) as (x, y, r), each at the first point of a spiral from the
/// origin where it overlaps none placed before.
pub fn pack(radii: &[f64]) -> Vec<(f64, f64, f64)> {
    let mut out: Vec<(f64, f64, f64)> = Vec::with_capacity(radii.len());
    let unit = radii.iter().copied().fold(0.0_f64, f64::max).max(1e-12);
    for &r in radii {
        let mut step = 0usize;
        loop {
            let a = step as f64 * 0.2;
            let d = unit * 0.02 * step as f64;
            let (x, y) = (d * a.cos(), d * a.sin());
            if out.iter().all(|&(px, py, pr)| ((x - px).powi(2) + (y - py).powi(2)).sqrt() >= r + pr + unit * 0.02) {
                out.push((x, y, r));
                break;
            }
            step += 1;
        }
    }
    out
}
