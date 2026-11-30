//! A small drawn glyph per plot type (Lucide has no box plot or violin), for the plot picker and the
//! Add view menu. Drawn in the current text colour at any size.

use garnish_viewmodels::session::StatPlotKind;
use gpui::{Bounds, Hsla, IntoElement, PathBuilder, Pixels, Styled as _, canvas, fill, point, px, size};

/// The glyph of `kind`, `side` px square, in `color`.
pub fn glyph(kind: StatPlotKind, side: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, _, window, _| {
            let (ox, oy) = (b.origin.x.as_f32(), b.origin.y.as_f32());
            let s = b.size.width.as_f32().min(b.size.height.as_f32()) / 18.0;
            let at = |x: f32, y: f32| point(px(ox + x * s), px(oy + y * s));
            let rect = |x: f32, y: f32, w: f32, h: f32, c: Hsla| fill(Bounds { origin: at(x, y), size: size(px(w * s), px(h * s)) }, c);
            let line = |pts: &[(f32, f32)], w: f32| {
                let mut p = PathBuilder::stroke(px(w * s));
                p.move_to(at(pts[0].0, pts[0].1));
                for &(x, y) in &pts[1..] {
                    p.line_to(at(x, y));
                }
                p.build().ok()
            };
            let dot = |x: f32, y: f32, r: f32| fill(Bounds { origin: at(x - r, y - r), size: size(px(2.0 * r * s), px(2.0 * r * s)) }, color).corner_radii(px(r * s));
            let soft = color.opacity(0.35);
            match kind {
                StatPlotKind::Histogram => {
                    for (i, h) in [4.0, 9.0, 13.0, 10.0, 6.0, 3.0].iter().enumerate() {
                        window.paint_quad(rect(1.5 + i as f32 * 2.6, 16.0 - h, 2.2, *h, color));
                    }
                }
                StatPlotKind::Box => {
                    for (cx, lo, q1, med, q3, hi) in [(5.0, 2.0, 6.0, 8.5, 11.0, 15.0), (13.0, 4.0, 7.0, 10.0, 12.5, 16.0)] {
                        if let Some(p) = line(&[(cx, lo), (cx, q1)], 1.2) {
                            window.paint_path(p, color);
                        }
                        if let Some(p) = line(&[(cx, q3), (cx, hi)], 1.2) {
                            window.paint_path(p, color);
                        }
                        window.paint_quad(rect(cx - 3.0, q1, 6.0, q3 - q1, soft));
                        if let Some(p) = line(&[(cx - 3.0, q1), (cx + 3.0, q1), (cx + 3.0, q3), (cx - 3.0, q3), (cx - 3.0, q1)], 1.1) {
                            window.paint_path(p, color);
                        }
                        if let Some(p) = line(&[(cx - 3.0, med), (cx + 3.0, med)], 1.6) {
                            window.paint_path(p, color);
                        }
                    }
                }
                StatPlotKind::Violin => {
                    for cx in [5.0_f32, 13.0] {
                        let widths = [0.4, 1.4, 2.8, 3.4, 2.2, 1.2, 0.4];
                        let ys: Vec<f32> = (0..widths.len()).map(|i| 2.0 + i as f32 * 2.2).collect();
                        let mut pts: Vec<(f32, f32)> = ys.iter().zip(widths).map(|(y, w)| (cx - w, *y)).collect();
                        pts.extend(ys.iter().zip(widths).rev().map(|(y, w)| (cx + w, *y)));
                        pts.push(pts[0]);
                        if let Some(p) = line(&pts, 1.2) {
                            window.paint_path(p, color);
                        }
                    }
                }
                StatPlotKind::Strip => {
                    for (x, y) in [(4.0, 5.0), (5.5, 9.0), (3.8, 12.0), (5.2, 14.5), (12.5, 3.0), (14.0, 6.5), (12.2, 9.5), (13.8, 12.0)] {
                        window.paint_quad(dot(x, y, 1.1));
                    }
                }
                StatPlotKind::Bar => {
                    for (x, h) in [(2.0, 8.0), (7.5, 12.0), (13.0, 6.0)] {
                        window.paint_quad(rect(x, 16.0 - h, 3.5, h, soft));
                        if let Some(p) = line(&[(x + 1.75, 16.0 - h - 2.5), (x + 1.75, 16.0 - h + 2.5)], 1.2) {
                            window.paint_path(p, color);
                        }
                        if let Some(p) = line(&[(x + 0.8, 16.0 - h - 2.5), (x + 2.7, 16.0 - h - 2.5)], 1.2) {
                            window.paint_path(p, color);
                        }
                    }
                }
                StatPlotKind::Scatter => {
                    for (x, y) in [(3.0, 14.0), (5.5, 11.5), (7.0, 12.5), (9.0, 8.5), (11.0, 9.5), (12.5, 6.0), (14.5, 4.0), (15.5, 5.5)] {
                        window.paint_quad(dot(x, y, 1.1));
                    }
                }
                StatPlotKind::Line => {
                    let pts = [(2.0, 13.0), (6.0, 9.0), (10.0, 10.5), (15.5, 4.0)];
                    if let Some(p) = line(&pts, 1.4) {
                        window.paint_path(p, color);
                    }
                    for (x, y) in pts {
                        window.paint_quad(dot(x, y, 1.2));
                    }
                }
            }
        },
    )
    .w(px(side))
    .h(px(side))
}
