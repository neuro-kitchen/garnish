//! Three measures in an isometric projection: the unit cube's three axes from one corner, points
//! drawn back to front (nearer ones larger and more opaque), coloured by group.

use garnish_core::Table;

use crate::error::{PlotError, PlotResult};
use crate::scene::{Anchor, Scene, Shape};

use super::frame::Frame;
use super::{Chart, data, need};

pub fn scatter_3d(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let (xc, yc) = (chart.need_x(table)?, chart.need_y(table)?);
    let zc = need(table, chart.z.as_deref(), "choose a third measure (z)")?;
    let (xs, ys, zs) = (data::measure(table, xc)?, data::measure(table, yc)?, data::measure(table, zc)?);
    let group = chart.group.as_deref().filter(|g| table.has(g));
    let labels = match group {
        Some(g) => table.labels(g)?,
        None => vec![String::new(); xs.len()],
    };
    let mut levels: Vec<String> = Vec::new();
    let mut pts = Vec::new();
    for i in 0..xs.len() {
        let (Some(x), Some(y), Some(z)) = (xs[i], ys[i], zs[i]) else { continue };
        let ci = match levels.iter().position(|l| *l == labels[i]) {
            Some(p) => p,
            None => {
                levels.push(labels[i].clone());
                levels.len() - 1
            }
        };
        pts.push((x, y, z, ci));
    }
    if pts.is_empty() {
        return Err(PlotError::Figure("no rows with all three measures".into()));
    }
    let (x0, x1) = data::range(pts.iter().map(|p| p.0));
    let (y0, y1) = data::range(pts.iter().map(|p| p.1));
    let (z0, z1) = data::range(pts.iter().map(|p| p.2));
    let mut f = Frame::new(chart);
    let area = f.area(chart, 24.0, 24.0, if group.is_some() { 140.0 } else { 24.0 }, 24.0);
    let (cx, cy) = area.center();
    let s = area.width().min(area.height()) * 0.62;
    let proj = |nx: f64, ny: f64, nz: f64| {
        let px = cx + (nx - 0.5) * s * 1.1 - (nz - 0.5) * s * 0.7;
        let py = cy - (ny - 0.5) * s + (nx - 0.5) * s * 0.32 + (nz - 0.5) * s * 0.32;
        (px, py, (nx + nz) / 2.0)
    };
    let o = proj(0.0, 0.0, 0.0);
    let axis = f.axis.clone();
    for (end, name) in [(proj(1.0, 0.0, 0.0), xc), (proj(0.0, 1.0, 0.0), yc), (proj(0.0, 0.0, 1.0), zc)] {
        f.line(vec![(o.0, o.1), (end.0, end.1)], &axis, 1.2, 1.0);
        f.text(end.0, end.1 - 6.0, table.axis_label(name), 1.0, Anchor::Middle, true);
    }
    let mut drawn: Vec<(f64, f64, f64, usize)> = pts
        .iter()
        .map(|&(x, y, z, ci)| {
            let (px, py, d) = proj((x - x0) / (x1 - x0), (y - y0) / (y1 - y0), (z - z0) / (z1 - z0));
            (px, py, d, ci)
        })
        .collect();
    // Back to front: depth grows toward the viewer (down and to the front corner)
    drawn.sort_by(|a, b| a.2.total_cmp(&b.2));
    let r = f.point_radius;
    for (px, py, d, ci) in drawn {
        let fill = f.color(ci);
        f.push(Shape::Circle { cx: px, cy: py, r: r * (0.8 + 0.6 * d), opacity: 0.45 + 0.5 * d, fill });
    }
    if group.is_some() {
        f.legend(area.right + 16.0, area.top + f.size, &levels);
    }
    Ok(f.finish())
}
