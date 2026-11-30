//! Scenes as SVG: the vector figure, and the source of the PDF and PNG exports. Plain SVG 1.1:
//! one element per shape, coordinates to two decimals, no scripts, no external references.
//!
//! The figure's spec rides along in `<metadata>` (JSON), so an SVG that garnish wrote can be
//! reopened as a figure, re-styled and redrawn, not only looked at.

use std::fmt::Write as _;

use crate::scene::{Anchor, Scene, Shape};

/// XML text with `&`, `<`, `>` and quotes escaped.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// A coordinate: two decimals, trailing zeros dropped.
fn n(v: f64) -> String {
    let s = format!("{v:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" { "0".into() } else { s.into() }
}

/// `scene` as an SVG document; `metadata`: JSON to keep inside it (the figure's spec).
pub fn to_svg(scene: &Scene, metadata: Option<&str>) -> String {
    let mut out = String::new();
    let (w, h) = (n(scene.width), n(scene.height));
    let _ = writeln!(
        out,
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}" font-family="{}">"#,
        escape(&scene.font_family)
    );
    if let Some(json) = metadata {
        let _ = writeln!(out, r#"<metadata id="garnish-figure">{}</metadata>"#, escape(json));
    }
    let _ = writeln!(out, r#"<rect width="100%" height="100%" fill="{}"/>"#, escape(&scene.background));
    for shape in &scene.shapes {
        match shape {
            Shape::Rect { x, y, width, height, fill, opacity, stroke } => {
                let stroke = stroke
                    .as_ref()
                    .map(|(c, w)| format!(r#" stroke="{}" stroke-width="{}""#, escape(c), n(*w)))
                    .unwrap_or_default();
                let _ = writeln!(
                    out,
                    r#"<rect x="{}" y="{}" width="{}" height="{}" fill="{}" fill-opacity="{}"{stroke}/>"#,
                    n(*x),
                    n(*y),
                    n(*width),
                    n(*height),
                    escape(fill),
                    n(*opacity)
                );
            }
            Shape::Line { points, stroke, width, opacity } => {
                let points: Vec<String> = points.iter().map(|(x, y)| format!("{},{}", n(*x), n(*y))).collect();
                let _ = writeln!(
                    out,
                    r#"<polyline points="{}" fill="none" stroke="{}" stroke-width="{}" stroke-opacity="{}" stroke-linecap="round" stroke-linejoin="round"/>"#,
                    points.join(" "),
                    escape(stroke),
                    n(*width),
                    n(*opacity)
                );
            }
            Shape::Circle { cx, cy, r, fill, opacity } => {
                let _ = writeln!(
                    out,
                    r#"<circle cx="{}" cy="{}" r="{}" fill="{}" fill-opacity="{}"/>"#,
                    n(*cx),
                    n(*cy),
                    n(*r),
                    escape(fill),
                    n(*opacity)
                );
            }
            Shape::Polygon { points, fill, opacity, stroke } => {
                let pts: Vec<String> = points.iter().map(|(x, y)| format!("{},{}", n(*x), n(*y))).collect();
                let stroke = stroke
                    .as_ref()
                    .map(|(c, w)| format!(r#" stroke="{}" stroke-width="{}""#, escape(c), n(*w)))
                    .unwrap_or_default();
                let _ = writeln!(
                    out,
                    r#"<polygon points="{}" fill="{}" fill-opacity="{}"{stroke}/>"#,
                    pts.join(" "),
                    escape(fill),
                    n(*opacity)
                );
            }
            Shape::Text { x, y, text, size, color, anchor, rotate, bold } => {
                let anchor = match anchor {
                    Anchor::Start => "start",
                    Anchor::Middle => "middle",
                    Anchor::End => "end",
                };
                let rotate = if *rotate != 0.0 {
                    format!(r#" transform="rotate({} {} {})""#, n(*rotate), n(*x), n(*y))
                } else {
                    String::new()
                };
                let weight = if *bold { r#" font-weight="600""# } else { "" };
                let _ = writeln!(
                    out,
                    r#"<text x="{}" y="{}" font-size="{}" fill="{}" text-anchor="{anchor}"{weight}{rotate}>{}</text>"#,
                    n(*x),
                    n(*y),
                    n(*size),
                    escape(color),
                    escape(text)
                );
            }
        }
    }
    out.push_str("</svg>\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_become_escaped_svg_elements() {
        let scene = Scene {
            width: 100.0,
            height: 50.0,
            background: "#fff".into(),
            font_family: "Inter".into(),
            shapes: vec![
                Shape::Circle { cx: 10.0, cy: 20.5, r: 3.0, fill: "#0072B2".into(), opacity: 0.85 },
                Shape::Text {
                    x: 5.0,
                    y: 5.0,
                    text: "a < b & c".into(),
                    size: 12.0,
                    color: "#000".into(),
                    anchor: Anchor::End,
                    rotate: -90.0,
                    bold: false,
                },
            ],
        };
        let svg = to_svg(&scene, Some(r#"{"layers":[]}"#));
        assert!(svg.starts_with("<svg "));
        assert!(svg.contains(r##"<circle cx="10" cy="20.5" r="3" fill="#0072B2" fill-opacity="0.85"/>"##));
        assert!(svg.contains("a &lt; b &amp; c"));
        assert!(svg.contains(r#"transform="rotate(-90 5 5)""#));
        assert!(svg.contains("&quot;layers&quot;"), "the figure's JSON, escaped");
        assert!(svg.ends_with("</svg>\n"));
    }
}
