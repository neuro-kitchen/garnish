//! From computed layers to a scene: margins around the panel (room for tick labels, axis titles,
//! the title, the legend), grid lines, axes, the marks, the legend.

use crate::build::{Built, Mark, XKind, XValue};
use crate::scale::{Continuous, Discrete};
use crate::scene::{Anchor, Scene, Shape, text_width};
use crate::spec::{Figure, Geom};
use crate::theme::Theme;

/// Where x values land: a band per level, or a continuous scale.
enum XScale {
    Bands(Discrete),
    Line(Continuous),
}

impl XScale {
    /// The pixel of a mark's x (its offset included).
    fn px(&self, mark: &Mark) -> f64 {
        match (self, mark.x) {
            (XScale::Bands(d), XValue::Level(i)) => d.center(i) + mark.x_offset * d.band(),
            (XScale::Line(c), XValue::Number(v)) => c.map(v + mark.x_offset),
            _ => f64::NAN,
        }
    }

    /// A share of the band in pixels (bars, boxes, caps); a fixed width on a continuous x.
    fn width(&self, share: f64) -> f64 {
        match self {
            XScale::Bands(d) => share * d.band(),
            XScale::Line(_) => share * 24.0,
        }
    }
}

fn text(x: f64, y: f64, content: &str, size: f64, color: &str, anchor: Anchor) -> Shape {
    Shape::Text { x, y, text: content.to_string(), size, color: color.into(), anchor, rotate: 0.0, bold: false }
}

fn segment(a: (f64, f64), b: (f64, f64), stroke: &str, width: f64) -> Shape {
    Shape::Line { points: vec![a, b], stroke: stroke.into(), width, opacity: 1.0 }
}

/// Lays `built` out at the figure's size and theme.
pub fn layout(built: &Built, figure: &Figure) -> Scene {
    let theme = Theme::named(figure.theme);
    // The figure's own palette (a person's choice) over the theme's
    let pick = |i: usize| -> String { if figure.palette.is_empty() { theme.color(i).to_string() } else { figure.palette[i % figure.palette.len()].clone() } };
    let st = &figure.style;
    let size = theme.font_size * st.font_scale.unwrap_or(1.0).clamp(0.5, 3.0);
    let fg: String = st.foreground.clone().unwrap_or_else(|| theme.text.to_string());
    let muted: String = st.foreground.clone().unwrap_or_else(|| theme.muted.to_string());
    let axis_col: String = st.foreground.clone().unwrap_or_else(|| theme.axis.to_string());
    let show_grid = st.grid.unwrap_or(true);
    let show_axes = st.axis_lines.unwrap_or(true);
    let legend_on = st.legend != crate::spec::LegendPosition::None;
    // Tick labels in the person's number format
    let fmt = |v: f64, auto: &str| -> String {
        match st.number_format {
            crate::spec::NumberFormat::Auto => auto.to_string(),
            crate::spec::NumberFormat::Plain => crate::scale::format_number(v, st.decimals.unwrap_or(2)),
            crate::spec::NumberFormat::Scientific => format!("{:.*e}", st.decimals.unwrap_or(1), v),
        }
    };
    // The y scale first: its tick labels set the left margin
    let mut ys: Vec<f64> = Vec::new();
    for layer in &built.layers {
        for m in &layer.marks {
            ys.push(m.y);
            ys.extend(m.ymin);
            ys.extend(m.ymax);
            if let Some(b) = &m.boxplot {
                ys.extend([b.lower, b.upper]);
                ys.extend(b.outliers.iter().copied());
            }
        }
    }
    let title_band = if figure.labels.title.is_some() { theme.title_size * 2.2 } else { 0.0 };
    let bracket_band = if figure.brackets.is_empty() {
        0.0
    } else {
        (figure.brackets.len() as f64) * (size * 1.9) + 6.0
    };
    let top = 14.0 + title_band + bracket_band;
    let bottom = figure.height - (size * 2.0 + 10.0 + size * 1.8);
    let y_probe = Continuous::new(ys.iter().copied(), &figure.y, built.y_zero, (bottom, top));
    let y_ticks: Vec<(f64, String)> = y_probe.ticks(st.ticks.unwrap_or(6).clamp(2, 20)).into_iter().map(|(v, l)| (v, fmt(v, &l))).collect();
    let widest = y_ticks.iter().map(|t| text_width(&t.1, size)).fold(0.0, f64::max);
    let left = 10.0 + size * 1.6 + 8.0 + widest + 6.0;
    let legend_width = if built.colors.is_empty() || !legend_on {
        0.0
    } else {
        let longest =
            built.colors.iter().chain(built.color_title.as_ref()).map(|l| text_width(l, size)).fold(0.0, f64::max);
        longest + 34.0
    };
    let right = figure.width - 14.0 - legend_width;
    let y = Continuous { range: (bottom, top), ..y_probe };
    let x = match &built.x {
        XKind::Discrete(levels) => XScale::Bands(Discrete { levels: levels.clone(), range: (left, right) }),
        XKind::Continuous => {
            let mut xs = Vec::new();
            for layer in &built.layers {
                for m in &layer.marks {
                    if let XValue::Number(v) = m.x {
                        xs.push(v + m.x_offset);
                    }
                    xs.extend(m.x_end);
                }
            }
            XScale::Line(Continuous::new(xs, &figure.x, false, (left, right)))
        }
    };

    let mut shapes = Vec::new();
    // Grid and axes: horizontal grid lines only, the panel unboxed
    let tick_len = match st.tick_direction {
        crate::spec::TickDirection::Out => 4.0,
        crate::spec::TickDirection::In => -4.0,
        crate::spec::TickDirection::None => 0.0,
    };
    let tick_rot = -(st.tick_angle as f64);
    let tick_anchor = if st.tick_angle > 0 { Anchor::End } else { Anchor::Middle };

    for (value, label) in &y_ticks {
        let py = y.map(*value);
        if show_grid {
            shapes.push(segment((left, py), (right, py), theme.grid, 1.0));
        }
        if show_axes && tick_len != 0.0 {
            shapes.push(segment((left, py), (left - tick_len, py), &axis_col, 1.0));
        }
        shapes.push(text(left - 6.0, py + size * 0.35, label, size, &muted, Anchor::End));
    }
    if show_axes {
        shapes.push(segment((left, bottom), (right, bottom), &axis_col, 1.0));
        shapes.push(segment((left, bottom), (left, top), &axis_col, 1.0));
    }
    match &x {
        XScale::Bands(d) => {
            for (i, level) in d.levels.iter().enumerate() {
                let px = d.center(i);
                if show_axes && tick_len != 0.0 {
                    shapes.push(segment((px, bottom), (px, bottom + tick_len), &axis_col, 1.0));
                }
                shapes.push(Shape::Text {
                    x: px,
                    y: bottom + 6.0 + size,
                    text: level.clone(),
                    size,
                    color: muted.clone(),
                    anchor: tick_anchor,
                    rotate: tick_rot,
                    bold: false,
                });
            }
        }
        XScale::Line(c) => {
            for (value, label) in c.ticks(7) {
                let px = c.map(value);
                let label = fmt(value, &label);
                if show_axes && tick_len != 0.0 {
                    shapes.push(segment((px, bottom), (px, bottom + tick_len), &axis_col, 1.0));
                }
                shapes.push(Shape::Text {
                    x: px,
                    y: bottom + 6.0 + size,
                    text: label,
                    size,
                    color: muted.clone(),
                    anchor: tick_anchor,
                    rotate: tick_rot,
                    bold: false,
                });
            }
        }
    }
    // Axis titles and the title
    shapes.push(text(
        (left + right) / 2.0,
        figure.height - 10.0,
        &built.x_title,
        size * 1.05,
        &fg,
        Anchor::Middle,
    ));
    shapes.push(Shape::Text {
        x: 10.0 + size,
        y: (top + bottom) / 2.0,
        text: built.y_title.clone(),
        size: size * 1.05,
        color: fg.clone(),
        anchor: Anchor::Middle,
        rotate: -90.0,
        bold: false,
    });
    if let Some(title) = &figure.labels.title {
        shapes.push(Shape::Text {
            x: left,
            y: 14.0 + theme.title_size,
            text: title.clone(),
            size: theme.title_size,
            color: fg.clone(),
            anchor: Anchor::Start,
            rotate: 0.0,
            bold: true,
        });
    }

    // The marks, layer by layer
    let base = y.map(if built.y_zero { 0.0f64.max(y.domain.0) } else { y.domain.0 });
    for layer in &built.layers {
        let fill = |m: &Mark| -> String {
            match (m.color, &layer.style.color) {
                (Some(i), _) => pick(i).to_string(),
                (None, Some(c)) => c.clone(),
                (None, None) => pick(0).to_string(),
            }
        };
        let alpha = layer.style.alpha;
        match layer.geom {
            Geom::Point => {
                for m in &layer.marks {
                    let r = layer.style.size.unwrap_or(theme.point_radius) * st.point_scale.unwrap_or(1.0).clamp(0.2, 5.0);
                    shapes.push(Shape::Circle {
                        cx: x.px(m),
                        cy: y.map(m.y),
                        r,
                        fill: fill(m),
                        opacity: alpha.unwrap_or(0.85),
                    });
                }
            }
            Geom::Line => {
                let mut groups: Vec<(String, Option<usize>, Vec<(f64, f64)>)> = Vec::new();
                for m in &layer.marks {
                    let point = (x.px(m), y.map(m.y));
                    match groups.iter_mut().find(|g| g.0 == m.group && g.1 == m.color) {
                        Some(g) => g.2.push(point),
                        None => groups.push((m.group.clone(), m.color, vec![point])),
                    }
                }
                for (_, color, mut points) in groups {
                    points.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let stroke = color
                        .map(|i| pick(i).to_string())
                        .or(layer.style.color.clone())
                        .unwrap_or(pick(0).into());
                    shapes.push(Shape::Line {
                        points,
                        stroke,
                        width: layer.style.size.unwrap_or(theme.line_width),
                        opacity: alpha.unwrap_or(1.0),
                    });
                }
            }
            Geom::Bar | Geom::Histogram => {
                for m in &layer.marks {
                    let (x0, x1) = match (m.x_end, &x) {
                        (Some(end), XScale::Line(c)) => (
                            c.map(match m.x {
                                XValue::Number(v) => v,
                                _ => end,
                            }),
                            c.map(end),
                        ),
                        _ => {
                            let w = x.width(m.width);
                            (x.px(m) - w / 2.0, x.px(m) + w / 2.0)
                        }
                    };
                    let top_px = y.map(m.y);
                    let gap = if layer.geom == Geom::Histogram { 1.0 } else { 0.0 };
                    shapes.push(Shape::Rect {
                        x: x0.min(x1) + gap / 2.0,
                        y: top_px.min(base),
                        width: ((x1 - x0).abs() - gap).max(0.5),
                        height: (base - top_px).abs(),
                        fill: fill(m),
                        opacity: alpha.unwrap_or(0.8),
                        stroke: None,
                    });
                }
            }
            Geom::ErrorBar => {
                for m in &layer.marks {
                    let (Some(lo), Some(hi)) = (m.ymin, m.ymax) else { continue };
                    let (px, half) = (x.px(m), x.width(m.width) / 2.0);
                    let stroke =
                        if m.color.is_some() || layer.style.color.is_some() { fill(m) } else { theme.text.to_string() };
                    let w = layer.style.size.unwrap_or(1.4);
                    shapes.push(segment((px, y.map(lo)), (px, y.map(hi)), &stroke, w));
                    shapes.push(segment((px - half, y.map(lo)), (px + half, y.map(lo)), &stroke, w));
                    shapes.push(segment((px - half, y.map(hi)), (px + half, y.map(hi)), &stroke, w));
                }
            }
            Geom::BoxPlot => {
                for m in &layer.marks {
                    let Some(b) = &m.boxplot else { continue };
                    let (px, w) = (x.px(m), x.width(m.width));
                    let color = fill(m);
                    shapes.push(segment((px, y.map(b.lower)), (px, y.map(b.q1)), theme.muted, 1.2));
                    shapes.push(segment((px, y.map(b.q3)), (px, y.map(b.upper)), theme.muted, 1.2));
                    shapes.push(Shape::Rect {
                        x: px - w / 2.0,
                        y: y.map(b.q3),
                        width: w,
                        height: (y.map(b.q1) - y.map(b.q3)).abs(),
                        fill: color.clone(),
                        opacity: alpha.unwrap_or(0.35),
                        stroke: Some((color.clone(), 1.2)),
                    });
                    shapes.push(segment((px - w / 2.0, y.map(b.median)), (px + w / 2.0, y.map(b.median)), &color, 2.2));
                    for o in &b.outliers {
                        shapes.push(Shape::Circle { cx: px, cy: y.map(*o), r: 2.4, fill: color.clone(), opacity: 0.9 });
                    }
                }
            }
            Geom::Violin => {
                for m in &layer.marks {
                    let Some(v) = &m.violin else { continue };
                    let (px, half_w) = (x.px(m), x.width(m.width) / 2.0);
                    let color = fill(m);
                    let mut pts = Vec::with_capacity(v.samples.len() * 2);
                    for &(yv, dens) in &v.samples {
                        pts.push((px + dens * half_w, y.map(yv)));
                    }
                    for &(yv, dens) in v.samples.iter().rev() {
                        pts.push((px - dens * half_w, y.map(yv)));
                    }
                    shapes.push(Shape::Polygon {
                        points: pts,
                        fill: color.clone(),
                        opacity: alpha.unwrap_or(0.35),
                        stroke: Some((color.clone(), 1.2)),
                    });
                    let med_y = y.map(v.median);
                    shapes.push(segment((px - half_w * 0.4, med_y), (px + half_w * 0.4, med_y), &color, 2.0));
                }
            }
        }
    }

    // Significance brackets above discrete x levels
    if !figure.brackets.is_empty()
        && let XScale::Bands(ref d) = x
    {
        let step = size * 1.9;
        let tick = (size * 0.45).max(4.0);
        for (idx, br) in figure.brackets.iter().enumerate() {
            let (Some(i0), Some(i1)) = (
                d.levels.iter().position(|l| l == &br.start),
                d.levels.iter().position(|l| l == &br.end),
            ) else {
                continue;
            };
            let x0 = d.center(i0);
            let x1 = d.center(i1);
            let by = match br.y {
                Some(data_y) => y.map(data_y),
                None => top - 8.0 - (idx as f64) * step,
            };
            shapes.push(segment((x0, by + tick), (x0, by), &fg, 1.1));
            shapes.push(segment((x0, by), (x1, by), &fg, 1.1));
            shapes.push(segment((x1, by), (x1, by + tick), &fg, 1.1));
            shapes.push(text((x0 + x1) / 2.0, by - 4.0, &br.label, size * 0.95, &fg, Anchor::Middle));
        }
    }

    // Multi-panel facet strip labels (when built.panels is populated)
    if !built.panels.is_empty() {
        let gap = 14.0;
        let cols = built.facet_cols.max(1);
        let rows = built.facet_rows.max(1);
        let panel_w = ((right - left) - gap * (cols - 1) as f64) / cols as f64;
        let panel_h = ((bottom - top) - gap * (rows - 1) as f64) / rows as f64;
        let strip_h = size * 1.5;
        for panel in &built.panels {
            let px0 = left + panel.col as f64 * (panel_w + gap);
            let py0 = top + panel.row as f64 * (panel_h + gap);
            shapes.push(Shape::Rect {
                x: px0,
                y: py0,
                width: panel_w,
                height: strip_h,
                fill: theme.grid.into(),
                opacity: 0.9,
                stroke: Some((theme.axis.into(), 0.7)),
            });
            shapes.push(text(
                px0 + panel_w / 2.0,
                py0 + strip_h * 0.72,
                &panel.label,
                size * 0.9,
                &fg,
                Anchor::Middle,
            ));
        }
    }

    // The legend: swatches and levels, to the right of the panel
    if !built.colors.is_empty() && legend_on {
        let lx = right + 18.0;
        let mut ly = top + size;
        if let Some(title) = &built.color_title {
            shapes.push(Shape::Text {
                x: lx,
                y: ly,
                text: title.clone(),
                size,
                color: fg.clone(),
                anchor: Anchor::Start,
                rotate: 0.0,
                bold: true,
            });
            ly += size * 1.6;
        }
        for (i, level) in built.colors.iter().enumerate() {
            shapes.push(Shape::Circle {
                cx: lx + 5.0,
                cy: ly - size * 0.35,
                r: 5.0,
                fill: pick(i).into(),
                opacity: 0.9,
            });
            shapes.push(text(lx + 16.0, ly, level, size, &muted, Anchor::Start));
            ly += size * 1.5;
        }
    }

    Scene {
        width: figure.width,
        height: figure.height,
        background: st.background.clone().unwrap_or_else(|| theme.background.to_string()),
        font_family: st.font_family.clone().unwrap_or_else(|| theme.font_family.into()),
        shapes,
    }
}
