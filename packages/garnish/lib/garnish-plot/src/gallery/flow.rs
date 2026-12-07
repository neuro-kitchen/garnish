//! Flows and networks. An edge list is the chart's `x` (source) and `group` (target) columns,
//! weighted by the sum of `y` per pair, or by the pair's row count without it.
//!
//! - Sankey: sources on the left, targets on the right, ribbons as wide as the flow; needs an edge
//!   list.
//! - Chord, arc, network and edge bundling: the edge list's nodes and edges; without one, the
//!   correlation network of the chosen measures (an edge where |r| ≥ 0.3, positive in the palette's
//!   first colour, negative in its second), said so under the plot.

use std::f64::consts::PI;

use garnish_core::Table;

use crate::error::{PlotError, PlotResult};
use crate::scene::{Anchor, Scene, Shape};

use super::frame::Frame;
use super::{Chart, ChartKind, data};

/// The smallest |r| drawn as an edge of a correlation network.
pub const MIN_R: f64 = 0.3;

/// A weighted edge between node indices; `sign` is r's for correlation networks, +1 otherwise.
#[derive(Debug, Clone, PartialEq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub weight: f64,
    pub sign: f64,
}

/// Nodes and edges.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Graph {
    pub nodes: Vec<String>,
    pub edges: Vec<Edge>,
}

impl Graph {
    fn node(&mut self, name: &str) -> usize {
        match self.nodes.iter().position(|n| n == name) {
            Some(i) => i,
            None => {
                self.nodes.push(name.into());
                self.nodes.len() - 1
            }
        }
    }
}

/// The chart's edge list as (sources, targets, flows): `None` when it has no source and target.
pub fn edge_list(
    chart: &Chart,
    table: &Table,
) -> PlotResult<Option<(Vec<String>, Vec<String>, Vec<(usize, usize, f64)>)>> {
    let (Some(src), Some(dst)) =
        (chart.x.as_deref().filter(|c| table.has(c)), chart.group.as_deref().filter(|c| table.has(c)))
    else {
        return Ok(None);
    };
    let (a, b) = (table.labels(src)?, table.labels(dst)?);
    let w: Vec<Option<f64>> = match chart.y.as_deref().filter(|y| table.has(y)) {
        Some(y) => data::measure(table, y)?,
        None => vec![Some(1.0); a.len()],
    };
    let (mut sources, mut targets): (Vec<String>, Vec<String>) = (Vec::new(), Vec::new());
    let mut flows: Vec<(usize, usize, f64)> = Vec::new();
    let index = |list: &mut Vec<String>, v: &str| match list.iter().position(|x| x == v) {
        Some(i) => i,
        None => {
            list.push(v.into());
            list.len() - 1
        }
    };
    for ((s, t), w) in a.iter().zip(&b).zip(w) {
        let Some(w) = w else { continue };
        if s.is_empty() || t.is_empty() {
            continue;
        }
        if w < 0.0 {
            return Err(PlotError::Figure("a flow's weight cannot be negative".into()));
        }
        let (i, j) = (index(&mut sources, s), index(&mut targets, t));
        match flows.iter_mut().find(|f| f.0 == i && f.1 == j) {
            Some(f) => f.2 += w,
            None => flows.push((i, j, w)),
        }
    }
    flows.retain(|f| f.2 > 0.0);
    if flows.is_empty() {
        return Err(PlotError::Figure("no flows: every weight is 0 or missing".into()));
    }
    Ok(Some((sources, targets, flows)))
}

/// Sources on the left and targets on the right, each as tall as its total flow, joined by ribbons
/// as wide as each flow.
pub fn sankey(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let (sources, targets, flows) = edge_list(chart, table)?.ok_or_else(|| {
        PlotError::Figure("a sankey needs a source (x) and a target (groups); its weight is y or the row count".into())
    })?;
    let total: f64 = flows.iter().map(|f| f.2).sum();
    let out_of = |i: usize| flows.iter().filter(|f| f.0 == i).map(|f| f.2).sum::<f64>();
    let into = |j: usize| flows.iter().filter(|f| f.1 == j).map(|f| f.2).sum::<f64>();
    let mut f = Frame::new(chart);
    let longest = sources.iter().chain(&targets).map(|n| n.chars().count()).max().unwrap_or(0) as f64;
    let margin = 16.0 + longest * f.size * 0.56;
    let area = f.area(chart, margin, 16.0, margin, 16.0);
    let gap = 8.0;
    let column = |sizes: &[f64]| -> (f64, Vec<f64>) {
        let k = sizes.len() as f64;
        let scale = (area.height() - gap * (k - 1.0)) / total;
        let mut y = area.top;
        let tops = sizes
            .iter()
            .map(|s| {
                let t = y;
                y += s * scale + gap;
                t
            })
            .collect();
        (scale, tops)
    };
    let s_sizes: Vec<f64> = (0..sources.len()).map(out_of).collect();
    let t_sizes: Vec<f64> = (0..targets.len()).map(into).collect();
    let (scale, s_tops) = column(&s_sizes);
    let (_, t_tops) = column(&t_sizes);
    let node_w = 12.0;
    let (xl, xr) = (area.left, area.right - node_w);
    // Where the next ribbon leaves each source and enters each target
    let mut s_next = s_tops.clone();
    let mut t_next = t_tops.clone();
    let mut order: Vec<usize> = (0..flows.len()).collect();
    order.sort_by_key(|&k| (flows[k].0, flows[k].1));
    for k in order {
        let (i, j, w) = flows[k];
        let h = w * scale;
        let (y0, y1) = (s_next[i], t_next[j]);
        s_next[i] += h;
        t_next[j] += h;
        let (a, b) = (xl + node_w, xr);
        let mut pts = bezier((a, y0), (b, y1), 24);
        pts.extend(bezier((b, y1 + h), (a, y0 + h), 24));
        let fill = f.color(i);
        f.push(Shape::Polygon { points: pts, fill, opacity: 0.4, stroke: None });
    }
    for (i, name) in sources.iter().enumerate() {
        let fill = f.color(i);
        f.push(Shape::Rect {
            x: xl,
            y: s_tops[i],
            width: node_w,
            height: s_sizes[i] * scale,
            fill,
            opacity: 0.95,
            stroke: None,
        });
        f.text(xl - 6.0, s_tops[i] + s_sizes[i] * scale / 2.0 + f.size * 0.35, name.clone(), 1.0, Anchor::End, false);
    }
    for (j, name) in targets.iter().enumerate() {
        let fg = f.fg.clone();
        f.push(Shape::Rect {
            x: xr,
            y: t_tops[j],
            width: node_w,
            height: t_sizes[j] * scale,
            fill: fg,
            opacity: 0.8,
            stroke: None,
        });
        f.text(
            xr + node_w + 6.0,
            t_tops[j] + t_sizes[j] * scale / 2.0 + f.size * 0.35,
            name.clone(),
            1.0,
            Anchor::Start,
            false,
        );
    }
    Ok(f.finish())
}

/// Chord, arc, network or edge bundling of the edge list, or of the chosen measures' correlations.
pub fn graph(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let (g, caption) = match edge_list(chart, table)? {
        Some((sources, targets, flows)) => {
            let mut g = Graph::default();
            for (i, j, w) in flows {
                let (a, b) = (g.node(&sources[i]), g.node(&targets[j]));
                g.edges.push(Edge { from: a, to: b, weight: w, sign: 1.0 });
            }
            (g, None)
        }
        None => {
            let cols = data::columns(chart, table, 3, 40)?;
            let m = data::correlation_matrix(table, &cols)?;
            let mut g = Graph { nodes: cols, edges: Vec::new() };
            for (i, row) in m.iter().enumerate() {
                for (j, r) in row.iter().enumerate().skip(i + 1) {
                    if let Some(r) = r.filter(|r| r.abs() >= MIN_R) {
                        g.edges.push(Edge { from: i, to: j, weight: r.abs(), sign: r.signum() });
                    }
                }
            }
            (g, Some(format!("correlation network: an edge where |r| ≥ {MIN_R}")))
        }
    };
    let max_w = g.edges.iter().map(|e| e.weight).fold(0.0_f64, f64::max).max(1e-300);
    let mut f = Frame::new(chart);
    let bottom = if caption.is_some() { 16.0 + 2.0 * f.size } else { 16.0 };
    let area = f.area(chart, 16.0, 16.0, 16.0, bottom);
    let (cx, cy) = area.center();
    let n = g.nodes.len();
    let rad = area.width().min(area.height()) / 2.0 - 3.0 * f.size;
    let on_circle: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let a = -PI / 2.0 + 2.0 * PI * i as f64 / n as f64;
            (cx + a.cos() * rad, cy + a.sin() * rad)
        })
        .collect();
    let pos: Vec<(f64, f64)> = match chart.kind {
        ChartKind::Arc => (0..n)
            .map(|i| (area.left + (i as f64 + 0.5) * area.width() / n as f64, area.bottom - 3.0 * f.size))
            .collect(),
        ChartKind::Network => force_layout(
            n,
            &g.edges,
            area.left + 3.0 * f.size,
            area.top + f.size,
            area.right - 3.0 * f.size,
            area.bottom - 2.0 * f.size,
        ),
        _ => on_circle.clone(),
    };
    let edge_colour = |f: &Frame, e: &Edge| {
        if caption.is_some() { f.color(if e.sign >= 0.0 { 0 } else { 1 }) } else { f.color(e.from) }
    };
    for e in &g.edges {
        let (a, b) = (pos[e.from], pos[e.to]);
        let width = 0.8 + 4.0 * e.weight / max_w;
        let col = edge_colour(&f, e);
        let pts = match chart.kind {
            ChartKind::Arc => {
                let (mx, r) = ((a.0 + b.0) / 2.0, (b.0 - a.0).abs() / 2.0);
                (0..=24)
                    .map(|s| {
                        let t = PI * s as f64 / 24.0;
                        (mx - t.cos() * r * (b.0 - a.0).signum(), a.1 - t.sin() * r.min(area.height() * 0.9))
                    })
                    .collect()
            }
            ChartKind::Network => vec![a, b],
            // Chord: through the centre; edge bundling: pulled most of the way to it
            kind => {
                let pull = if kind == ChartKind::EdgeBundling { 0.85 } else { 1.0 };
                let mid = ((a.0 + b.0) / 2.0, (a.1 + b.1) / 2.0);
                let c = (mid.0 + (cx - mid.0) * pull, mid.1 + (cy - mid.1) * pull);
                quadratic(a, c, b, 24)
            }
        };
        f.line(pts, &col, width, 0.6);
    }
    let r = f.point_radius * 2.2;
    for (i, name) in g.nodes.iter().enumerate() {
        let (x, y) = pos[i];
        let fill = if caption.is_some() { f.fg.clone() } else { f.color(i) };
        f.push(Shape::Circle { cx: x, cy: y, r, fill, opacity: 0.95 });
        let (lx, ly, anchor) = match chart.kind {
            ChartKind::Arc => (x, y + 2.0 * f.size, Anchor::Middle),
            ChartKind::Network => (x, y - r - 4.0, Anchor::Middle),
            _ => {
                let (dx, dy) = ((x - cx) / rad, (y - cy) / rad);
                let anchor = if dx > 0.2 {
                    Anchor::Start
                } else if dx < -0.2 {
                    Anchor::End
                } else {
                    Anchor::Middle
                };
                (x + dx * (r + 6.0), y + dy * (r + 6.0) + f.size * 0.35, anchor)
            }
        };
        f.text(lx, ly, name.clone(), 1.0, anchor, false);
    }
    if let Some(c) = caption {
        let (x, y) = ((area.left + area.right) / 2.0, f.scene.height - f.size);
        f.label(x, y, c, Anchor::Middle);
    }
    Ok(f.finish())
}

/// A horizontal S-curve from `a` to `b` (a cubic Bézier with its control points halfway across).
fn bezier(a: (f64, f64), b: (f64, f64), segments: usize) -> Vec<(f64, f64)> {
    let mx = (a.0 + b.0) / 2.0;
    let (c1, c2) = ((mx, a.1), (mx, b.1));
    (0..=segments)
        .map(|s| {
            let t = s as f64 / segments as f64;
            let u = 1.0 - t;
            let w = [u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t];
            (w[0] * a.0 + w[1] * c1.0 + w[2] * c2.0 + w[3] * b.0, w[0] * a.1 + w[1] * c1.1 + w[2] * c2.1 + w[3] * b.1)
        })
        .collect()
}

/// A quadratic Bézier from `a` to `b` bent toward `c`.
fn quadratic(a: (f64, f64), c: (f64, f64), b: (f64, f64), segments: usize) -> Vec<(f64, f64)> {
    (0..=segments)
        .map(|s| {
            let t = s as f64 / segments as f64;
            let u = 1.0 - t;
            (u * u * a.0 + 2.0 * u * t * c.0 + t * t * b.0, u * u * a.1 + 2.0 * u * t * c.1 + t * t * b.1)
        })
        .collect()
}

/// Fruchterman–Reingold (1991) from a circle, 300 rounds with a cooling step, edges pulling by
/// their weight; fitted to the box. Deterministic: the same graph lays out the same way.
pub fn force_layout(n: usize, edges: &[Edge], left: f64, top: f64, right: f64, bottom: f64) -> Vec<(f64, f64)> {
    if n == 0 {
        return Vec::new();
    }
    let k = (1.0 / n as f64).sqrt();
    let mut p: Vec<(f64, f64)> = (0..n)
        .map(|i| {
            let a = 2.0 * PI * i as f64 / n as f64;
            (0.5 + 0.4 * a.cos(), 0.5 + 0.4 * a.sin())
        })
        .collect();
    let max_w = edges.iter().map(|e| e.weight).fold(0.0_f64, f64::max).max(1e-300);
    let rounds = 300;
    for round in 0..rounds {
        let temp = 0.1 * (1.0 - round as f64 / rounds as f64);
        let mut d = vec![(0.0, 0.0); n];
        for i in 0..n {
            for j in 0..n {
                if i == j {
                    continue;
                }
                let (dx, dy) = (p[i].0 - p[j].0, p[i].1 - p[j].1);
                let dist = (dx * dx + dy * dy).sqrt().max(1e-6);
                let push = k * k / dist;
                d[i].0 += dx / dist * push;
                d[i].1 += dy / dist * push;
            }
        }
        for e in edges {
            let (dx, dy) = (p[e.from].0 - p[e.to].0, p[e.from].1 - p[e.to].1);
            let dist = (dx * dx + dy * dy).sqrt().max(1e-6);
            let pull = dist * dist / k * (e.weight / max_w);
            d[e.from].0 -= dx / dist * pull;
            d[e.from].1 -= dy / dist * pull;
            d[e.to].0 += dx / dist * pull;
            d[e.to].1 += dy / dist * pull;
        }
        for i in 0..n {
            let len = (d[i].0 * d[i].0 + d[i].1 * d[i].1).sqrt().max(1e-12);
            let step = len.min(temp);
            p[i].0 += d[i].0 / len * step;
            p[i].1 += d[i].1 / len * step;
        }
    }
    let (x0, x1) = data::range(p.iter().map(|q| q.0));
    let (y0, y1) = data::range(p.iter().map(|q| q.1));
    p.into_iter()
        .map(|(x, y)| (left + (x - x0) / (x1 - x0) * (right - left), top + (y - y0) / (y1 - y0) * (bottom - top)))
        .collect()
}
