//! What every gallery plot draws on: the chart's theme with its [`PlotStyle`](crate::PlotStyle)
//! applied (background, colours, font, sizes, grid, axis lines, number format), its palette, a
//! title, and value axes with nice ticks, as the grammar's layout does.

use crate::scale::{Continuous, format_number};
use crate::scene::{Anchor, Scene, Shape};
use crate::spec::{NumberFormat, ScaleSpec};
use crate::theme::Theme;

use super::Chart;

/// A plot's rectangle in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Area {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Area {
    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }

    pub fn center(&self) -> (f64, f64) {
        ((self.left + self.right) / 2.0, (self.top + self.bottom) / 2.0)
    }
}

/// The scene being drawn and the look it is drawn in.
pub struct Frame {
    pub scene: Scene,
    /// Text and marks' outline colour.
    pub fg: String,
    /// Tick labels, axis titles.
    pub muted: String,
    pub axis: String,
    pub grid: String,
    /// Tick labels and legend (px).
    pub size: f64,
    pub title_size: f64,
    pub point_radius: f64,
    pub line_width: f64,
    show_grid: bool,
    show_axes: bool,
    ticks: usize,
    number_format: NumberFormat,
    decimals: Option<usize>,
    palette: Vec<String>,
}

impl Frame {
    /// A blank scene in `chart`'s look, with its title when it has one.
    pub fn new(chart: &Chart) -> Self {
        let theme = Theme::named(chart.theme);
        let st = &chart.style;
        let scale = st.font_scale.unwrap_or(1.0).clamp(0.5, 3.0);
        let palette = if chart.palette.is_empty() {
            theme.palette.iter().map(|c| c.to_string()).collect()
        } else {
            chart.palette.clone()
        };
        let mut f = Self {
            scene: Scene {
                width: chart.width,
                height: chart.height,
                background: st.background.clone().unwrap_or_else(|| theme.background.into()),
                font_family: st.font_family.clone().unwrap_or_else(|| theme.font_family.into()),
                shapes: Vec::new(),
            },
            fg: st.foreground.clone().unwrap_or_else(|| theme.text.into()),
            muted: st.foreground.clone().unwrap_or_else(|| theme.muted.into()),
            axis: st.foreground.clone().unwrap_or_else(|| theme.axis.into()),
            grid: theme.grid.into(),
            size: theme.font_size * scale,
            title_size: theme.title_size * scale,
            point_radius: theme.point_radius * st.point_scale.unwrap_or(1.0).clamp(0.2, 5.0),
            line_width: theme.line_width,
            show_grid: st.grid.unwrap_or(true),
            show_axes: st.axis_lines.unwrap_or(true),
            ticks: st.ticks.unwrap_or(6).clamp(2, 20),
            number_format: st.number_format,
            decimals: st.decimals,
            palette,
        };
        if let Some(t) = chart.title.as_deref().filter(|t| !t.is_empty()) {
            let x = chart.width / 2.0;
            let size = f.title_size;
            f.push(Shape::Text {
                x,
                y: 8.0 + size,
                text: t.into(),
                size,
                color: f.fg.clone(),
                anchor: Anchor::Middle,
                rotate: 0.0,
                bold: true,
            });
        }
        f
    }

    /// The colour of category `i`.
    pub fn color(&self, i: usize) -> String {
        self.palette[i % self.palette.len()].clone()
    }

    /// The plot's rectangle inside margins (left, top, right, bottom), below the title.
    pub fn area(&self, chart: &Chart, left: f64, top: f64, right: f64, bottom: f64) -> Area {
        let title = if chart.title.as_deref().is_some_and(|t| !t.is_empty()) { self.title_size + 10.0 } else { 0.0 };
        Area { left, top: top + title, right: self.scene.width - right, bottom: self.scene.height - bottom }
    }

    pub fn push(&mut self, shape: Shape) {
        self.scene.shapes.push(shape);
    }

    /// Text in the muted colour at the frame's size.
    pub fn label(&mut self, x: f64, y: f64, text: impl Into<String>, anchor: Anchor) {
        let (size, color) = (self.size, self.muted.clone());
        self.push(Shape::Text { x, y, text: text.into(), size, color, anchor, rotate: 0.0, bold: false });
    }

    /// Text in the foreground colour, `scale` times the frame's size.
    pub fn text(&mut self, x: f64, y: f64, text: impl Into<String>, scale: f64, anchor: Anchor, bold: bool) {
        let (size, color) = (self.size * scale, self.fg.clone());
        self.push(Shape::Text { x, y, text: text.into(), size, color, anchor, rotate: 0.0, bold });
    }

    pub fn line(&mut self, points: Vec<(f64, f64)>, stroke: &str, width: f64, opacity: f64) {
        self.push(Shape::Line { points, stroke: stroke.into(), width, opacity });
    }

    /// A tick's label in the chart's number format.
    pub fn format(&self, v: f64, auto: &str) -> String {
        match self.number_format {
            NumberFormat::Auto => auto.into(),
            NumberFormat::Plain => format_number(v, self.decimals.unwrap_or(2)),
            NumberFormat::Scientific => format!("{v:.*e}", self.decimals.unwrap_or(2)).replace('-', "−"),
        }
    }

    /// A continuous scale over `values` along `range` (pixels).
    pub fn scale(values: impl IntoIterator<Item = f64>, include_zero: bool, range: (f64, f64)) -> Continuous {
        Continuous::new(values, &ScaleSpec::default(), include_zero, range)
    }

    /// The y axis of `y` at the area's left, with grid lines across, and its title.
    pub fn y_axis(&mut self, area: Area, y: &Continuous, title: &str) {
        for (v, auto) in y.ticks(self.ticks) {
            let py = y.map(v);
            if self.show_grid {
                let grid = self.grid.clone();
                self.line(vec![(area.left, py), (area.right, py)], &grid, 1.0, 1.0);
            }
            let text = self.format(v, &auto);
            self.label(area.left - 6.0, py + self.size * 0.35, text, Anchor::End);
        }
        if self.show_axes {
            let axis = self.axis.clone();
            self.line(vec![(area.left, area.top), (area.left, area.bottom)], &axis, 1.0, 1.0);
        }
        if !title.is_empty() {
            let (size, color) = (self.size, self.muted.clone());
            let (x, yy) = (area.left - 44.0, (area.top + area.bottom) / 2.0);
            self.push(Shape::Text {
                x,
                y: yy,
                text: title.into(),
                size,
                color,
                anchor: Anchor::Middle,
                rotate: -90.0,
                bold: false,
            });
        }
    }

    /// The x axis of `x` along the area's bottom, and its title.
    pub fn x_axis(&mut self, area: Area, x: &Continuous, title: &str) {
        for (v, auto) in x.ticks(self.ticks) {
            let px = x.map(v);
            let text = self.format(v, &auto);
            self.label(px, area.bottom + 6.0 + self.size, text, Anchor::Middle);
        }
        if self.show_axes {
            let axis = self.axis.clone();
            self.line(vec![(area.left, area.bottom), (area.right, area.bottom)], &axis, 1.0, 1.0);
        }
        if !title.is_empty() {
            let y = area.bottom + 2.0 * self.size + 14.0;
            self.label((area.left + area.right) / 2.0, y, title, Anchor::Middle);
        }
    }

    /// A legend of `labels` in the palette's colours, from (x, y) downwards.
    pub fn legend(&mut self, x: f64, y: f64, labels: &[String]) {
        let step = self.size * 1.7;
        for (i, l) in labels.iter().enumerate() {
            let ly = y + i as f64 * step;
            let side = self.size;
            let fill = self.color(i);
            self.push(Shape::Rect {
                x,
                y: ly - side * 0.8,
                width: side,
                height: side,
                fill,
                opacity: 0.9,
                stroke: None,
            });
            self.text(x + side + 6.0, ly, l.clone(), 1.0, Anchor::Start, false);
        }
    }

    pub fn finish(self) -> Scene {
        self.scene
    }
}
