//! Pure GPUI vector renderer for [`garnish_plot::scene::Scene`].
//!
//! Draws rects, lines, circles, polygons, and GPU-shaped text labels on `color::canvas()`, scaled
//! uniformly to fit the available viewport while preserving aspect ratio.

use garnish_plot::scene::{Anchor, Scene, Shape};
use gpui::{
    Bounds, Corners, Font, FontWeight, Hsla, IntoElement, ParentElement, PathBuilder, Pixels, Point, SharedString,
    Styled, TextAlign, TextRun, canvas, div, fill, point, px, rgb, size,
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
fn fit_scene(bounds: Bounds<Pixels>, scene_w: f64, scene_h: f64, pad: f32) -> (Point<Pixels>, f32) {
    let avail_w = (bounds.size.width.as_f32() - 2.0 * pad).max(1.0);
    let avail_h = (bounds.size.height.as_f32() - 2.0 * pad).max(1.0);
    let sw = (scene_w as f32).max(1.0);
    let sh = (scene_h as f32).max(1.0);
    let scale = (avail_w / sw).min(avail_h / sh);
    let ox = bounds.origin.x.as_f32() + (bounds.size.width.as_f32() - sw * scale) * 0.5;
    let oy = bounds.origin.y.as_f32() + (bounds.size.height.as_f32() - sh * scale) * 0.5;
    (point(px(ox), px(oy)), scale)
}

fn paint_scene(
    scene: &Scene,
    bounds: Bounds<Pixels>,
    pad: f32,
    paint_paper: bool,
    paint_text: bool,
    window: &mut gpui::Window,
    cx: &mut gpui::App,
) {
    let (origin, scale) = fit_scene(bounds, scene.width, scene.height, pad);
    let map_pt = |x: f64, y: f64| -> Point<Pixels> {
        point(px(origin.x.as_f32() + (x as f32) * scale), px(origin.y.as_f32() + (y as f32) * scale))
    };

    if paint_paper {
        let bg = parse_color(&scene.background, 1.0);
        let paper = Bounds::new(origin, size(px((scene.width as f32) * scale), px((scene.height as f32) * scale)));
        window.paint_quad(fill(paper, bg).corner_radii(Corners::all(px(4.0))));
    }

    for shape in &scene.shapes {
        match shape {
            Shape::Rect { x, y, width, height, fill: fill_hex, opacity, stroke } => {
                // In mini sparkline mode, skip full-canvas background rects
                if !paint_paper && *width > scene.width * 0.7 && *height > scene.height * 0.7 {
                    continue;
                }
                let p0 = map_pt(*x, *y);
                let rect = Bounds::new(p0, size(px((*width as f32) * scale), px((*height as f32) * scale)));
                if !fill_hex.eq_ignore_ascii_case("none") && *opacity > 0.0 {
                    window.paint_quad(fill(rect, parse_color(fill_hex, *opacity)));
                }
                if let Some((stroke_hex, stroke_w)) = stroke {
                    let mut pb = PathBuilder::stroke(px(((*stroke_w as f32) * scale).max(1.0)));
                    pb.move_to(map_pt(*x, *y));
                    pb.line_to(map_pt(*x + *width, *y));
                    pb.line_to(map_pt(*x + *width, *y + *height));
                    pb.line_to(map_pt(*x, *y + *height));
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
                let mut pb = PathBuilder::stroke(px(((*width as f32) * scale).max(1.2)));
                pb.move_to(map_pt(points[0].0, points[0].1));
                for &(px_x, px_y) in &points[1..] {
                    pb.line_to(map_pt(px_x, px_y));
                }
                if let Ok(path) = pb.build() {
                    window.paint_path(path, parse_color(stroke, *opacity));
                }
            }
            Shape::Circle { cx: cx_p, cy: cy_p, r, fill: fill_hex, opacity } => {
                let rad = ((*r as f32) * scale).max(2.0);
                let center = map_pt(*cx_p, *cy_p);
                let circle_bounds = Bounds::new(
                    point(px(center.x.as_f32() - rad), px(center.y.as_f32() - rad)),
                    size(px(rad * 2.0), px(rad * 2.0)),
                );
                window.paint_quad(
                    fill(circle_bounds, parse_color(fill_hex, *opacity)).corner_radii(Corners::all(px(rad))),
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
            Shape::Text { x, y, text, size: font_px, color: hex, anchor, rotate, bold } => {
                if !paint_text || text.is_empty() || rotate.abs() > 1.0 {
                    continue;
                }
                let scaled_px = ((*font_px as f32) * scale).clamp(8.5, 22.0);
                let font_size = px(scaled_px);
                let font = Font {
                    family: theme::fonts::UI.into(),
                    weight: if *bold { FontWeight::SEMIBOLD } else { FontWeight::NORMAL },
                    ..Default::default()
                };
                let run = TextRun {
                    len: text.len(),
                    font,
                    color: parse_color(hex, 1.0),
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let shaped = window.text_system().shape_line(SharedString::from(text.clone()), font_size, &[run], None);
                let pt = map_pt(*x, *y);
                let left = match anchor {
                    Anchor::Start => pt.x.as_f32(),
                    Anchor::Middle => pt.x.as_f32() - shaped.width.as_f32() * 0.5,
                    Anchor::End => pt.x.as_f32() - shaped.width.as_f32(),
                };
                let top = pt.y.as_f32() - scaled_px * 0.85;
                let _ = shaped.paint(point(px(left), px(top)), px(scaled_px * 1.2), TextAlign::Left, None, window, cx);
            }
        }
    }
}

/// Full publication figure canvas on `color::canvas()` with uniformly scaled vector geometry and
/// GPU-shaped text labels.
pub fn scene_canvas(scene: &Scene) -> impl IntoElement {
    let scene_owned = scene.clone();
    div()
        .size_full()
        .bg(color::canvas())
        .border_1()
        .border_color(color::border())
        .rounded(px(theme::RADIUS_LG))
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    paint_scene(&scene_owned, bounds, 16.0, true, true, window, cx);
                },
            )
            .size_full(),
        )
}

/// Clean, text-free sparkline preview for homepage example cards on `color::canvas()`.
pub fn mini_canvas(scene: &Scene) -> impl IntoElement {
    let scene_owned = scene.clone();
    div()
        .size_full()
        .bg(color::canvas())
        .border_1()
        .border_color(color::border())
        .rounded(px(theme::RADIUS))
        .overflow_hidden()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, cx| {
                    paint_scene(&scene_owned, bounds, 8.0, false, false, window, cx);
                },
            )
            .size_full(),
        )
}
