//! Pure GPUI vector renderer for [`garnish_plot::scene::Scene`].
//!
//! Draws rects, lines, circles, polygons, and text labels on `color::canvas()`, scaled uniformly
//! to fit the available viewport while preserving aspect ratio.

use garnish_plot::scene::{Anchor, Scene, Shape};
use gpui::{
    Bounds, Corners, FontWeight, Hsla, IntoElement, ParentElement, PathBuilder, Pixels, Point, Styled, canvas, div,
    fill, point, px, rgb, size,
};
use kitchen_ui::theme::{self, color};

/// Parses a `#RRGGBB` or `#RGB` CSS hex string with an opacity factor into GPUI `Hsla`.
fn parse_color(hex: &str, opacity: f64) -> Hsla {
    let s = hex.trim().trim_start_matches('#');
    let code = if s.len() == 6 {
        u32::from_str_radix(s, 16).unwrap_or(0x888888)
    } else if s.len() == 3 {
        let r = u32::from_str_radix(&s[0..1], 16).unwrap_or(8);
        let g = u32::from_str_radix(&s[1..2], 16).unwrap_or(8);
        let b = u32::from_str_radix(&s[2..3], 16).unwrap_or(8);
        (r * 17) << 16 | (g * 17) << 8 | (b * 17)
    } else {
        0x888888
    };
    let mut c: Hsla = rgb(code).into();
    c.a = opacity.clamp(0.0, 1.0) as f32;
    c
}

/// Computes uniform `(origin, scale)` to fit a `(scene_w, scene_h)` figure inside `bounds`.
fn fit_scene(bounds: Bounds<Pixels>, scene_w: f64, scene_h: f64) -> (Point<Pixels>, f32) {
    let pad = 16.0_f32;
    let avail_w = (bounds.size.width.as_f32() - 2.0 * pad).max(1.0);
    let avail_h = (bounds.size.height.as_f32() - 2.0 * pad).max(1.0);
    let sw = (scene_w as f32).max(1.0);
    let sh = (scene_h as f32).max(1.0);
    let scale = (avail_w / sw).min(avail_h / sh);
    let ox = bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - sw * scale) * 0.5;
    let oy = bounds.origin.y.as_f32() + (bounds.size.height.as_f32() - sh * scale) * 0.5;
    (point(px(ox), px(oy)), scale)
}

/// Renders a [`Scene`] inside a framed `color::canvas()` container.
///
/// Vector geometry (`Rect`, `Line`, `Circle`, `Polygon`) is painted directly on the GPU canvas;
/// text labels (`Text`) are positioned on top at matching scene coordinates.
pub fn scene_canvas(scene: &Scene) -> impl IntoElement {
    let scene_for_paint = scene.clone();
    let sw = scene.width as f32;
    let sh = scene.height as f32;

    let vector_layer = canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let (origin, scale) = fit_scene(bounds, scene_for_paint.width, scene_for_paint.height);
            let map_pt = |x: f64, y: f64| -> Point<Pixels> {
                point(
                    px(origin.x.as_f32() + (x as f32) * scale),
                    px(origin.y.as_f32() + (y as f32) * scale),
                )
            };

            // Figure paper background
            let bg = parse_color(&scene_for_paint.background, 1.0);
            let paper = Bounds::new(
                origin,
                size(px((scene_for_paint.width as f32) * scale), px((scene_for_paint.height as f32) * scale)),
            );
            window.paint_quad(fill(paper, bg));

            for shape in &scene_for_paint.shapes {
                match shape {
                    Shape::Rect { x, y, width, height, fill: fill_hex, opacity, stroke } => {
                        let p0 = map_pt(*x, *y);
                        let rect = Bounds::new(
                            p0,
                            size(px((*width as f32) * scale), px((*height as f32) * scale)),
                        );
                        if !fill_hex.eq_ignore_ascii_case("none") && *opacity > 0.0 {
                            window.paint_quad(fill(rect, parse_color(fill_hex, *opacity)));
                        }
                        if let Some((stroke_hex, stroke_w)) = stroke {
                            let mut pb = PathBuilder::stroke(px(((*stroke_w as f32) * scale).max(1.0)));
                            let x0 = *x;
                            let y0 = *y;
                            let x1 = *x + *width;
                            let y1 = *y + *height;
                            pb.move_to(map_pt(x0, y0));
                            pb.line_to(map_pt(x1, y0));
                            pb.line_to(map_pt(x1, y1));
                            pb.line_to(map_pt(x0, y1));
                            pb.close();
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, parse_color(stroke_hex, 1.0));
                            }
                        }
                    }
                    Shape::Line { points, stroke, width, opacity } => {
                        if points.len() < 2 {
                            continue;
                        }
                        let mut pb = PathBuilder::stroke(px(((*width as f32) * scale).max(1.0)));
                        pb.move_to(map_pt(points[0].0, points[0].1));
                        for &(px_x, px_y) in &points[1..] {
                            pb.line_to(map_pt(px_x, px_y));
                        }
                        if let Ok(path) = pb.build() {
                            window.paint_path(path, parse_color(stroke, *opacity));
                        }
                    }
                    Shape::Circle { cx, cy, r, fill: fill_hex, opacity } => {
                        let rad = ((*r as f32) * scale).max(1.5);
                        let center = map_pt(*cx, *cy);
                        let circle_bounds = Bounds::new(
                            point(px(center.x.as_f32() - rad), px(center.y.as_f32() - rad)),
                            size(px(rad * 2.0), px(rad * 2.0)),
                        );
                        window.paint_quad(
                            fill(circle_bounds, parse_color(fill_hex, *opacity))
                                .corner_radii(Corners::all(px(rad))),
                        );
                    }
                    Shape::Polygon { points, fill: fill_hex, opacity, stroke } => {
                        if points.len() < 3 {
                            continue;
                        }
                        if !fill_hex.eq_ignore_ascii_case("none") && *opacity > 0.0 {
                            let mut pb = PathBuilder::fill();
                            pb.move_to(map_pt(points[0].0, points[0].1));
                            for &(px_x, px_y) in &points[1..] {
                                pb.line_to(map_pt(px_x, px_y));
                            }
                            pb.close();
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, parse_color(fill_hex, *opacity));
                            }
                        }
                        if let Some((stroke_hex, stroke_w)) = stroke {
                            let mut pb = PathBuilder::stroke(px(((*stroke_w as f32) * scale).max(1.0)));
                            pb.move_to(map_pt(points[0].0, points[0].1));
                            for &(px_x, px_y) in &points[1..] {
                                pb.line_to(map_pt(px_x, px_y));
                            }
                            pb.close();
                            if let Ok(path) = pb.build() {
                                window.paint_path(path, parse_color(stroke_hex, 1.0));
                            }
                        }
                    }
                    Shape::Text { .. } => {}
                }
            }
        },
    )
    .size_full();

    // Text labels overlay at native scene coordinates (centered container matching scene size)
    let labels = scene.shapes.iter().filter_map(|shape| {
        let Shape::Text { x, y, text, size: font_px, color: hex, anchor, rotate, bold } = shape else {
            return None;
        };
        // Skip rotated y-axis title from naive horizontal box overlap; show non-rotated labels cleanly
        if rotate.abs() > 1.0 {
            return None;
        }
        let est_w = garnish_plot::scene::text_width(text, *font_px) as f32;
        let left = match anchor {
            Anchor::Start => *x as f32,
            Anchor::Middle => (*x as f32) - est_w * 0.5,
            Anchor::End => (*x as f32) - est_w,
        };
        let top = (*y as f32) - (*font_px as f32) * 0.85;
        let mut el = div()
            .absolute()
            .left(px(left.max(0.0)))
            .top(px(top.max(0.0)))
            .text_size(px((*font_px as f32).clamp(10.0, 20.0)))
            .text_color(parse_color(hex, 1.0))
            .whitespace_nowrap()
            .child(text.clone());
        if *bold {
            el = el.font_weight(FontWeight::SEMIBOLD);
        }
        Some(el)
    });

    div()
        .relative()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(color::canvas())
        .border_1()
        .border_color(color::border())
        .rounded(px(theme::RADIUS_LG))
        .overflow_hidden()
        .child(
            div()
                .relative()
                .w(px(sw))
                .h(px(sh))
                .max_w_full()
                .max_h_full()
                .child(vector_layer)
                .children(labels),
        )
}
