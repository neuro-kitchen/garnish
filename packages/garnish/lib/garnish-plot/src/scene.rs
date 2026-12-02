//! A figure as shapes in pixels: what every renderer draws (SVG here; GPUI for the interactive
//! view later). Nothing in it knows about data. It travels as JSON: a runtime draws, a page shows.

use serde::{Deserialize, Serialize};

/// Where text sits relative to its point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Anchor {
    Start,
    Middle,
    End,
}

/// One shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Rect {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
        fill: String,
        opacity: f64,
        stroke: Option<(String, f64)>,
    },
    /// A polyline (two points: a segment).
    Line {
        points: Vec<(f64, f64)>,
        stroke: String,
        width: f64,
        opacity: f64,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        fill: String,
        opacity: f64,
    },
    /// A closed filled polygon (violins, ribbons).
    Polygon {
        points: Vec<(f64, f64)>,
        fill: String,
        opacity: f64,
        stroke: Option<(String, f64)>,
    },
    /// `rotate`: degrees, about the point (−90: reading upwards, for a y axis title).
    Text {
        x: f64,
        y: f64,
        text: String,
        size: f64,
        color: String,
        anchor: Anchor,
        rotate: f64,
        bold: bool,
    },
}

/// A figure ready to draw.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Scene {
    pub width: f64,
    pub height: f64,
    pub background: String,
    pub font_family: String,
    pub shapes: Vec<Shape>,
}

/// About how wide `text` is at `size` px (no font is measured: a fair average for sans-serif
/// text, enough to leave room for labels).
pub fn text_width(text: &str, size: f64) -> f64 {
    text.chars().count() as f64 * 0.56 * size
}
