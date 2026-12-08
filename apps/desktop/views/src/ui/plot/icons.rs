//! A small drawn glyph per plot type (Lucide has no box plot, violin, ridgeline, sankey, etc.),
//! for the Plot Settings gallery grid and the Add View menu. Drawn in the current text colour at any size.

use garnish_app_viewmodels::session::PlotKind;
use gpui::{Bounds, Hsla, IntoElement, PathBuilder, Pixels, Styled as _, canvas, fill, point, px, size};

/// The glyph of `kind`, `side` px square, in `color`.
pub fn glyph(kind: PlotKind, side: f32, color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b: Bounds<Pixels>, _, window, _| {
            let (ox, oy) = (b.origin.x.as_f32(), b.origin.y.as_f32());
            let s = b.size.width.as_f32().min(b.size.height.as_f32()) / 18.0;
            let at = |x: f32, y: f32| point(px(ox + x * s), px(oy + y * s));
            let rect = |x: f32, y: f32, w: f32, h: f32, c: Hsla| {
                fill(Bounds { origin: at(x, y), size: size(px(w * s), px(h * s)) }, c)
            };
            let line = |pts: &[(f32, f32)], w: f32| {
                let mut p = PathBuilder::stroke(px(w * s));
                p.move_to(at(pts[0].0, pts[0].1));
                for &(x, y) in &pts[1..] {
                    p.line_to(at(x, y));
                }
                p.build().ok()
            };
            let dot = |x: f32, y: f32, r: f32, c: Hsla| {
                fill(Bounds { origin: at(x - r, y - r), size: size(px(2.0 * r * s), px(2.0 * r * s)) }, c)
                    .corner_radii(px(r * s))
            };
            let ring = |cx: f32, cy: f32, r: f32, w: f32| {
                let n = 18;
                let pts: Vec<(f32, f32)> = (0..=n)
                    .map(|i| {
                        let a = std::f32::consts::TAU * i as f32 / n as f32;
                        (cx + r * a.cos(), cy + r * a.sin())
                    })
                    .collect();
                line(&pts, w)
            };
            let soft = color.opacity(0.32);
            let mid = color.opacity(0.62);

            match kind {
                // ── Distribution ──────────────────────────────────────────────
                PlotKind::Histogram => {
                    for (i, h) in [4.0, 9.0, 13.0, 10.0, 6.0, 3.0].iter().enumerate() {
                        window.paint_quad(rect(1.5 + i as f32 * 2.6, 16.0 - h, 2.2, *h, color));
                    }
                }
                PlotKind::Box => {
                    for (cx, lo, q1, med, q3, hi) in
                        [(5.0, 2.0, 6.0, 8.5, 11.0, 15.0), (13.0, 4.0, 7.0, 10.0, 12.5, 16.0)]
                    {
                        if let Some(p) = line(&[(cx, lo), (cx, q1)], 1.2) {
                            window.paint_path(p, color);
                        }
                        if let Some(p) = line(&[(cx, q3), (cx, hi)], 1.2) {
                            window.paint_path(p, color);
                        }
                        window.paint_quad(rect(cx - 3.0, q1, 6.0, q3 - q1, soft));
                        if let Some(p) =
                            line(&[(cx - 3.0, q1), (cx + 3.0, q1), (cx + 3.0, q3), (cx - 3.0, q3), (cx - 3.0, q1)], 1.1)
                        {
                            window.paint_path(p, color);
                        }
                        if let Some(p) = line(&[(cx - 3.0, med), (cx + 3.0, med)], 1.6) {
                            window.paint_path(p, color);
                        }
                    }
                }
                PlotKind::Violin => {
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
                PlotKind::Density => {
                    let pts =
                        [(1.5, 15.0), (4.0, 13.5), (6.5, 6.0), (9.0, 3.5), (11.5, 7.0), (14.0, 13.0), (16.5, 15.0)];
                    if let Some(p) = line(&pts, 1.4) {
                        window.paint_path(p, color);
                    }
                    if let Some(p) = line(&[(1.5, 15.0), (16.5, 15.0)], 1.0) {
                        window.paint_path(p, mid);
                    }
                }
                PlotKind::Ridgeline => {
                    for (dy, peak) in [(0.0, 7.5), (4.0, 10.5), (8.0, 8.5)] {
                        let pts = [
                            (2.0, 7.0 + dy),
                            (peak - 3.0, 6.5 + dy),
                            (peak, 2.5 + dy),
                            (peak + 3.0, 6.5 + dy),
                            (16.0, 7.0 + dy),
                        ];
                        if let Some(p) = line(&pts, 1.2) {
                            window.paint_path(p, color);
                        }
                    }
                }
                PlotKind::Beeswarm => {
                    for (x, y) in [
                        (4.2, 4.5),
                        (5.6, 8.5),
                        (3.8, 9.2),
                        (6.4, 9.8),
                        (4.8, 13.5),
                        (12.2, 3.5),
                        (13.6, 6.8),
                        (11.8, 7.4),
                        (14.4, 8.0),
                        (13.0, 11.8),
                    ] {
                        window.paint_quad(dot(x, y, 1.1, color));
                    }
                }
                PlotKind::Qq => {
                    if let Some(p) = line(&[(2.5, 15.5), (15.5, 2.5)], 1.1) {
                        window.paint_path(p, mid);
                    }
                    for (x, y) in [(3.5, 14.8), (6.0, 12.0), (8.8, 9.0), (11.5, 6.3), (14.2, 3.2)] {
                        window.paint_quad(dot(x, y, 1.15, color));
                    }
                }

                // ── Correlation ───────────────────────────────────────────────
                PlotKind::Scatter => {
                    for (x, y) in [
                        (3.0, 14.0),
                        (5.5, 11.5),
                        (7.0, 12.5),
                        (9.0, 8.5),
                        (11.0, 9.5),
                        (12.5, 6.0),
                        (14.5, 4.0),
                        (15.5, 5.5),
                    ] {
                        window.paint_quad(dot(x, y, 1.1, color));
                    }
                }
                PlotKind::Heatmap => {
                    let shades = [0.85, 0.45, 0.25, 0.40, 0.90, 0.55, 0.20, 0.60, 0.80];
                    for r in 0..3 {
                        for c in 0..3 {
                            window.paint_quad(rect(
                                2.0 + c as f32 * 4.8,
                                2.0 + r as f32 * 4.8,
                                4.1,
                                4.1,
                                color.opacity(shades[r * 3 + c]),
                            ));
                        }
                    }
                }
                PlotKind::Correlogram => {
                    let radii = [1.8, 1.0, 0.7, 1.0, 1.8, 1.3, 0.7, 1.3, 1.8];
                    for r in 0..3 {
                        for c in 0..3 {
                            let cx = 4.0 + c as f32 * 5.0;
                            let cy = 4.0 + r as f32 * 5.0;
                            let op = if r == c { 0.95 } else { 0.55 };
                            window.paint_quad(dot(cx, cy, radii[r * 3 + c], color.opacity(op)));
                        }
                    }
                }
                PlotKind::Bubble => {
                    for (x, y, r, op) in
                        [(4.5, 13.0, 1.8, 0.65), (9.0, 8.5, 3.0, 0.45), (13.5, 5.0, 2.2, 0.85), (13.0, 12.5, 1.3, 0.75)]
                    {
                        window.paint_quad(dot(x, y, r, color.opacity(op)));
                    }
                }
                PlotKind::ConnectedScatter => {
                    let pts = [(2.5, 14.0), (6.0, 9.5), (9.5, 12.0), (12.5, 6.5), (15.5, 3.5)];
                    if let Some(p) = line(&pts, 1.2) {
                        window.paint_path(p, mid);
                    }
                    for (x, y) in pts {
                        window.paint_quad(dot(x, y, 1.3, color));
                    }
                }
                PlotKind::Density2d => {
                    for (r, w) in [(6.2, 1.0), (4.0, 1.1), (1.9, 1.2)] {
                        if let Some(p) = ring(9.0, 9.0, r, w) {
                            window.paint_path(p, color);
                        }
                    }
                }

                // ── Ranking ───────────────────────────────────────────────────
                PlotKind::Bar => {
                    for (x, h) in [(2.0, 8.0), (7.5, 12.5), (13.0, 6.0)] {
                        window.paint_quad(rect(x, 16.0 - h, 3.5, h, color));
                    }
                }
                PlotKind::Radar => {
                    if let Some(p) = ring(9.0, 9.0, 6.5, 0.9) {
                        window.paint_path(p, soft);
                    }
                    let poly = [(9.0, 3.0), (14.5, 7.5), (12.0, 14.5), (5.5, 13.0), (4.0, 7.0), (9.0, 3.0)];
                    if let Some(p) = line(&poly, 1.3) {
                        window.paint_path(p, color);
                    }
                }
                PlotKind::Wordcloud => {
                    window.paint_quad(rect(3.5, 7.0, 11.0, 3.0, color));
                    window.paint_quad(rect(5.5, 3.5, 7.0, 2.2, mid));
                    window.paint_quad(rect(2.5, 11.5, 6.0, 2.0, mid));
                    window.paint_quad(rect(9.5, 11.5, 5.5, 2.0, soft));
                }
                PlotKind::Parallel => {
                    for x in [3.0, 9.0, 15.0] {
                        if let Some(p) = line(&[(x, 2.5), (x, 15.5)], 1.0) {
                            window.paint_path(p, soft);
                        }
                    }
                    for pts in [
                        [(3.0, 5.0), (9.0, 12.0), (15.0, 6.0)],
                        [(3.0, 12.5), (9.0, 5.5), (15.0, 11.0)],
                        [(3.0, 8.5), (9.0, 9.0), (15.0, 4.0)],
                    ] {
                        if let Some(p) = line(&pts, 1.2) {
                            window.paint_path(p, color);
                        }
                    }
                }
                PlotKind::Lollipop => {
                    for (y, x) in [(4.0, 14.5), (9.0, 11.0), (14.0, 7.5)] {
                        if let Some(p) = line(&[(2.5, y), (x, y)], 1.2) {
                            window.paint_path(p, mid);
                        }
                        window.paint_quad(dot(x, y, 1.6, color));
                    }
                }
                PlotKind::CircularBar => {
                    for i in 0..8 {
                        let a = std::f32::consts::TAU * i as f32 / 8.0;
                        let r1 = 3.2;
                        let r2 = 5.0 + (i % 3) as f32 * 1.4;
                        if let Some(p) = line(
                            &[(9.0 + r1 * a.cos(), 9.0 + r1 * a.sin()), (9.0 + r2 * a.cos(), 9.0 + r2 * a.sin())],
                            1.6,
                        ) {
                            window.paint_path(p, color);
                        }
                    }
                }

                // ── Part of a whole ───────────────────────────────────────────
                PlotKind::GroupedStackedBar => {
                    for (x, h1, h2) in [(2.5, 5.0, 4.5), (7.5, 7.0, 5.0), (12.5, 4.0, 4.0)] {
                        window.paint_quad(rect(x, 16.0 - h1, 3.2, h1, color));
                        window.paint_quad(rect(x, 16.0 - h1 - h2, 3.2, h2, soft));
                    }
                }
                PlotKind::Treemap => {
                    window.paint_quad(rect(2.0, 2.0, 7.5, 14.0, color));
                    window.paint_quad(rect(10.5, 2.0, 5.5, 7.5, mid));
                    window.paint_quad(rect(10.5, 10.5, 5.5, 5.5, soft));
                }
                PlotKind::Doughnut => {
                    if let Some(p) = ring(9.0, 9.0, 5.2, 3.0) {
                        window.paint_path(p, color);
                    }
                }
                PlotKind::Pie => {
                    window.paint_quad(dot(9.0, 9.0, 6.5, soft));
                    if let Some(p) = ring(9.0, 9.0, 6.5, 1.2) {
                        window.paint_path(p, color);
                    }
                    if let Some(p) = line(&[(9.0, 9.0), (9.0, 2.5)], 1.2) {
                        window.paint_path(p, color);
                    }
                    if let Some(p) = line(&[(9.0, 9.0), (14.8, 12.0)], 1.2) {
                        window.paint_path(p, color);
                    }
                }
                PlotKind::Dendrogram => {
                    if let Some(p) = line(&[(3.0, 15.0), (3.0, 9.0), (8.0, 9.0), (8.0, 15.0)], 1.2) {
                        window.paint_path(p, color);
                    }
                    if let Some(p) = line(&[(5.5, 9.0), (5.5, 4.0), (13.5, 4.0), (13.5, 15.0)], 1.2) {
                        window.paint_path(p, color);
                    }
                }
                PlotKind::CircularPacking => {
                    if let Some(p) = ring(9.0, 9.0, 6.8, 1.0) {
                        window.paint_path(p, mid);
                    }
                    window.paint_quad(dot(6.8, 8.5, 2.5, soft));
                    window.paint_quad(dot(11.8, 7.5, 1.8, color));
                    window.paint_quad(dot(10.5, 12.2, 1.6, mid));
                }
                PlotKind::Waffle => {
                    for r in 0..3 {
                        for c in 0..3 {
                            let op = if r * 3 + c < 6 { 0.9 } else { 0.25 };
                            window.paint_quad(rect(
                                2.5 + c as f32 * 4.6,
                                2.5 + r as f32 * 4.6,
                                3.6,
                                3.6,
                                color.opacity(op),
                            ));
                        }
                    }
                }

                // ── Evolution ─────────────────────────────────────────────────
                PlotKind::Line | PlotKind::TimeSeries => {
                    let pts = [(2.0, 13.0), (6.0, 9.0), (10.0, 10.5), (15.5, 4.0)];
                    if let Some(p) = line(&pts, 1.4) {
                        window.paint_path(p, color);
                    }
                    for (x, y) in pts {
                        window.paint_quad(dot(x, y, 1.15, color));
                    }
                }
                PlotKind::Area => {
                    let pts = [(2.0, 15.0), (2.0, 11.0), (7.0, 6.5), (11.5, 8.5), (16.0, 4.0), (16.0, 15.0)];
                    if let Some(p) = line(&pts, 1.3) {
                        window.paint_path(p, color);
                    }
                    window.paint_quad(rect(2.5, 10.5, 13.0, 4.2, soft));
                }
                PlotKind::StackedArea => {
                    if let Some(p) = line(&[(2.0, 12.0), (7.0, 9.5), (12.0, 11.0), (16.0, 8.0)], 1.2) {
                        window.paint_path(p, mid);
                    }
                    if let Some(p) = line(&[(2.0, 8.5), (7.0, 4.5), (12.0, 6.5), (16.0, 3.5)], 1.3) {
                        window.paint_path(p, color);
                    }
                }
                PlotKind::Streamchart => {
                    if let Some(p) = line(&[(2.0, 9.0), (6.5, 5.0), (11.5, 6.5), (16.0, 9.0)], 1.3) {
                        window.paint_path(p, color);
                    }
                    if let Some(p) = line(&[(2.0, 9.0), (6.5, 13.0), (11.5, 11.5), (16.0, 9.0)], 1.3) {
                        window.paint_path(p, mid);
                    }
                }

                // ── Flow ──────────────────────────────────────────────────────
                PlotKind::Chord => {
                    if let Some(p) = ring(9.0, 9.0, 6.4, 1.1) {
                        window.paint_path(p, mid);
                    }
                    if let Some(p) = line(&[(4.5, 4.5), (9.0, 9.0), (13.5, 13.5)], 1.2) {
                        window.paint_path(p, color);
                    }
                    if let Some(p) = line(&[(13.5, 4.5), (9.0, 9.5), (5.0, 13.5)], 1.2) {
                        window.paint_path(p, color);
                    }
                }
                PlotKind::Network => {
                    let nodes = [(4.0, 5.0), (14.0, 4.5), (9.0, 10.0), (4.5, 14.0), (14.5, 13.5)];
                    for (a, b) in [(0, 2), (1, 2), (2, 3), (2, 4), (0, 1)] {
                        if let Some(p) = line(&[nodes[a], nodes[b]], 1.0) {
                            window.paint_path(p, mid);
                        }
                    }
                    for (x, y) in nodes {
                        window.paint_quad(dot(x, y, 1.5, color));
                    }
                }
                PlotKind::Sankey => {
                    window.paint_quad(rect(2.0, 3.0, 2.2, 5.5, color));
                    window.paint_quad(rect(2.0, 10.0, 2.2, 5.0, mid));
                    window.paint_quad(rect(13.8, 3.0, 2.2, 4.0, color));
                    window.paint_quad(rect(13.8, 8.5, 2.2, 6.5, mid));
                    if let Some(p) = line(&[(4.2, 5.5), (9.0, 5.5), (13.8, 5.0)], 2.0) {
                        window.paint_path(p, soft);
                    }
                    if let Some(p) = line(&[(4.2, 12.0), (9.0, 11.5), (13.8, 12.0)], 2.2) {
                        window.paint_path(p, soft);
                    }
                }
                PlotKind::Arc => {
                    if let Some(p) = line(&[(2.0, 14.0), (16.0, 14.0)], 1.0) {
                        window.paint_path(p, soft);
                    }
                    for x in [3.5, 7.5, 11.5, 14.5] {
                        window.paint_quad(dot(x, 14.0, 1.2, color));
                    }
                    if let Some(p) = line(&[(3.5, 14.0), (7.5, 6.0), (11.5, 14.0)], 1.2) {
                        window.paint_path(p, color);
                    }
                    if let Some(p) = line(&[(7.5, 14.0), (11.0, 8.5), (14.5, 14.0)], 1.1) {
                        window.paint_path(p, mid);
                    }
                }
                PlotKind::EdgeBundling => {
                    if let Some(p) = ring(9.0, 9.0, 6.5, 0.9) {
                        window.paint_path(p, soft);
                    }
                    for (a, b) in [((4.0, 5.5), (14.0, 12.5)), ((4.0, 12.5), (14.0, 5.5)), ((9.0, 2.8), (13.5, 13.5))] {
                        if let Some(p) = line(&[a, (9.0, 9.0), b], 1.1) {
                            window.paint_path(p, color);
                        }
                    }
                }
            }
        },
    )
    .w(px(side))
    .h(px(side))
}
