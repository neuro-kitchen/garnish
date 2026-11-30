//! Vector [`Scene`] builders for the expanded R Graph Gallery plot families:
//! 3D Scatter projection, Density, Ridgeline, Q–Q, Heatmap, Correlogram, Density 2D,
//! Spider/Radar, Parallel, Wordcloud, Lollipop, Circular Barplot, Grouped/Stacked Bar,
//! Treemap, Pie, Doughnut, Dendrogram, Circular Packing, Waffle, Area, Stacked Area,
//! Streamchart, Chord, Network, Sankey, Arc, and Edge Bundling.

use std::f64::consts::PI;

use garnish_core::Table;
use garnish_plot::scene::{Anchor, Scene, Shape};

use crate::session::{StatPlotKind, StatViewDoc};

fn pal_color(palette: &[String], idx: usize) -> String {
    const FALLBACK: [&str; 6] = ["#e06c2c", "#46b87a", "#5b9cf6", "#e5a93c", "#b589f7", "#38c6bd"];
    if !palette.is_empty() {
        palette[idx % palette.len()].clone()
    } else {
        FALLBACK[idx % FALLBACK.len()].to_string()
    }
}

fn bg_and_fg(dark: bool) -> (String, String, String) {
    if dark {
        ("#0e1014".into(), "#eceef2".into(), "#2c313c".into())
    } else {
        ("#ffffff".into(), "#16181d".into(), "#d8dde6".into())
    }
}

fn base_scene(dark: bool, w: f64, h: f64) -> (Scene, String, String) {
    let (bg, fg, grid) = bg_and_fg(dark);
    let scene = Scene {
        width: w,
        height: h,
        background: bg,
        font_family: "IBM Plex Sans".into(),
        shapes: Vec::new(),
    };
    (scene, fg, grid)
}

fn numeric_cols(view: &StatViewDoc, t: &Table) -> Vec<String> {
    let mut cols: Vec<String> = view.columns.iter().filter(|c| t.is_numeric(c)).cloned().collect();
    if cols.is_empty() {
        cols = t.names().into_iter().filter(|c| t.is_numeric(c)).collect();
    }
    cols
}

fn group_means(t: &Table, y: &str, group_col: Option<&str>) -> Vec<(String, f64, Vec<f64>)> {
    let Ok(vals) = t.values(y) else { return Vec::new() };
    let labels: Vec<String> = group_col
        .and_then(|g| t.labels(g).ok())
        .unwrap_or_else(|| vec!["all".into(); vals.len()]);
    let mut order: Vec<String> = Vec::new();
    let mut buckets: Vec<Vec<f64>> = Vec::new();
    for (v, l) in vals.into_iter().zip(labels.into_iter()) {
        let Some(x) = v.filter(|x| x.is_finite()) else { continue };
        let key = if l.is_empty() { "other".into() } else { l };
        if let Some(pos) = order.iter().position(|k| k == &key) {
            buckets[pos].push(x);
        } else {
            order.push(key);
            buckets.push(vec![x]);
        }
    }
    order
        .into_iter()
        .zip(buckets)
        .map(|(k, v)| {
            let m = v.iter().sum::<f64>() / v.len().max(1) as f64;
            (k, m, v)
        })
        .collect()
}

fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n < 2 {
        return 0.0;
    }
    let ma = a[..n].iter().sum::<f64>() / n as f64;
    let mb = b[..n].iter().sum::<f64>() / n as f64;
    let mut num = 0.0;
    let mut da = 0.0;
    let mut db = 0.0;
    for i in 0..n {
        let xa = a[i] - ma;
        let xb = b[i] - mb;
        num += xa * xb;
        da += xa * xa;
        db += xb * xb;
    }
    let den = (da * db).sqrt();
    if den > 1e-12 { (num / den).clamp(-1.0, 1.0) } else { 0.0 }
}

/// Renders a custom vector [`Scene`] for R Graph Gallery plots not handled directly by
/// `garnish_plot::build` (including 3D Scatter when `view.z` is set).
pub fn custom_scene(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Option<Result<Scene, String>> {
    // 3D Scatter projection when Z is selected on Scatter or Bubble
    if matches!(view.kind, StatPlotKind::Scatter | StatPlotKind::Bubble) && view.z.is_some() {
        return Some(render_scatter_3d(view, t, dark, palette));
    }

    match view.kind {
        StatPlotKind::Density | StatPlotKind::Ridgeline => Some(render_density_or_ridge(view, t, dark, palette)),
        StatPlotKind::Qq => Some(render_qq(view, t, dark, palette)),
        StatPlotKind::Heatmap | StatPlotKind::Correlogram => Some(render_matrix(view, t, dark, palette)),
        StatPlotKind::Density2d => Some(render_density_2d(view, t, dark, palette)),
        StatPlotKind::Lollipop => Some(render_lollipop(view, t, dark, palette)),
        StatPlotKind::Radar => Some(render_radar(view, t, dark, palette)),
        StatPlotKind::Parallel => Some(render_parallel(view, t, dark, palette)),
        StatPlotKind::CircularBar => Some(render_circular_bar(view, t, dark, palette)),
        StatPlotKind::Wordcloud => Some(render_wordcloud(view, t, dark, palette)),
        StatPlotKind::GroupedStackedBar => Some(render_grouped_stacked_bar(view, t, dark, palette)),
        StatPlotKind::Pie | StatPlotKind::Doughnut => Some(render_pie_or_doughnut(view, t, dark, palette)),
        StatPlotKind::Treemap => Some(render_treemap(view, t, dark, palette)),
        StatPlotKind::Waffle => Some(render_waffle(view, t, dark, palette)),
        StatPlotKind::CircularPacking => Some(render_circular_packing(view, t, dark, palette)),
        StatPlotKind::Dendrogram => Some(render_dendrogram(view, t, dark, palette)),
        StatPlotKind::Area | StatPlotKind::StackedArea | StatPlotKind::Streamchart => {
            Some(render_area_family(view, t, dark, palette))
        }
        StatPlotKind::Chord | StatPlotKind::Network | StatPlotKind::Sankey | StatPlotKind::Arc | StatPlotKind::EdgeBundling => {
            Some(render_flow_family(view, t, dark, palette))
        }
        _ => None,
    }
}

fn render_scatter_3d(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let x_col = view.x.as_deref().ok_or("choose X column")?;
    let y_col = view.y.as_deref().ok_or("choose Y column")?;
    let z_col = view.z.as_deref().ok_or("choose Z column")?;
    let xs = t.values(x_col).map_err(|e| e.to_string())?;
    let ys = t.values(y_col).map_err(|e| e.to_string())?;
    let zs = t.values(z_col).map_err(|e| e.to_string())?;
    let c_col = view.color_by.as_deref().or(view.groups.as_deref());
    let labels = c_col
        .and_then(|c| t.labels(c).ok())
        .unwrap_or_else(|| vec!["all".into(); xs.len()]);

    let mut pts = Vec::new();
    let mut cats = Vec::new();
    for i in 0..xs.len().min(ys.len()).min(zs.len()) {
        if let (Some(x), Some(y), Some(z)) = (xs[i], ys[i], zs[i])
            && x.is_finite()
            && y.is_finite()
            && z.is_finite()
        {
            let lbl = labels.get(i).cloned().unwrap_or_default();
            let ci = if let Some(p) = cats.iter().position(|c| c == &lbl) {
                p
            } else {
                cats.push(lbl);
                cats.len() - 1
            };
            pts.push((x, y, z, ci));
        }
    }
    if pts.is_empty() {
        return Err("no finite (x, y, z) rows".into());
    }

    let min_max = |iter: Box<dyn Iterator<Item = f64>>| {
        let mut lo = f64::INFINITY;
        let mut hi = f64::NEG_INFINITY;
        for v in iter {
            lo = lo.min(v);
            hi = hi.max(v);
        }
        (lo, if (hi - lo).abs() < 1e-12 { lo + 1.0 } else { hi })
    };
    let (x0, x1) = min_max(Box::new(pts.iter().map(|p| p.0)));
    let (y0, y1) = min_max(Box::new(pts.iter().map(|p| p.1)));
    let (z0, z1) = min_max(Box::new(pts.iter().map(|p| p.2)));

    let (mut scene, fg, grid) = base_scene(dark, 640.0, 340.0);
    let (cx, cy, scale) = (320.0, 190.0, 145.0);
    let proj = |nx: f64, ny: f64, nz: f64| -> (f64, f64, f64) {
        // Isometric 3D projection
        let px = cx + (nx - 0.5) * scale * 1.15 - (nz - 0.5) * scale * 0.72;
        let py = cy - (ny - 0.5) * scale * 1.05 + (nx - 0.5) * scale * 0.34 + (nz - 0.5) * scale * 0.34;
        let depth = (nx + nz) * 0.5;
        (px, py, depth)
    };

    // Draw 3D wireframe box axes
    let corners = [
        proj(0.0, 0.0, 0.0),
        proj(1.0, 0.0, 0.0),
        proj(0.0, 1.0, 0.0),
        proj(0.0, 0.0, 1.0),
    ];
    for (end, lbl) in [(corners[1], x_col), (corners[2], y_col), (corners[3], z_col)] {
        scene.shapes.push(Shape::Line {
            points: vec![(corners[0].0, corners[0].1), (end.0, end.1)],
            stroke: grid.clone(),
            width: 1.5,
            opacity: 0.9,
        });
        scene.shapes.push(Shape::Text {
            x: end.0,
            y: end.1 - 6.0,
            text: lbl.to_string(),
            size: 11.0,
            color: fg.clone(),
            anchor: Anchor::Middle,
            rotate: 0.0,
            bold: true,
        });
    }

    let mut projected: Vec<(f64, f64, f64, usize)> = pts
        .iter()
        .map(|&(x, y, z, ci)| {
            let (px, py, d) = proj((x - x0) / (x1 - x0), (y - y0) / (y1 - y0), (z - z0) / (z1 - z0));
            (px, py, d, ci)
        })
        .collect();
    projected.sort_by(|a, b| a.2.total_cmp(&b.2));

    for (px, py, d, ci) in projected {
        scene.shapes.push(Shape::Circle {
            cx: px,
            cy: py,
            r: 3.0 + d * 2.4,
            fill: pal_color(palette, ci),
            opacity: 0.45 + d * 0.5,
        });
    }
    Ok(scene)
}

fn render_density_or_ridge(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let y = view.y.as_deref().ok_or("choose a measure")?;
    let groups = group_means(t, y, view.groups.as_deref());
    if groups.is_empty() {
        return Err("no numeric data".into());
    }
    let (mut scene, fg, grid) = base_scene(dark, 640.0, 340.0);
    let all: Vec<f64> = groups.iter().flat_map(|g| g.2.iter().copied()).collect();
    let lo = all.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let span = (hi - lo).max(1e-6);
    let ridge = view.kind == StatPlotKind::Ridgeline;
    let n_pts = 48usize;
    let (pad_l, pad_r, pad_t, pad_b) = (76.0, 24.0, 24.0, 38.0);
    let pw = 640.0 - pad_l - pad_r;
    let ph = 340.0 - pad_t - pad_b;
    let bw = span * 0.12;

    for (gi, (label, _, vals)) in groups.iter().enumerate() {
        let base_y = if ridge {
            pad_t + ((gi + 1) as f64 / groups.len().max(1) as f64) * ph
        } else {
            pad_t + ph
        };
        let max_h = if ridge { (ph / groups.len().max(1) as f64) * 1.15 } else { ph * 0.88 };
        let mut dens = Vec::with_capacity(n_pts);
        let mut dmax = 1e-9_f64;
        for i in 0..n_pts {
            let x = lo + (i as f64 / (n_pts - 1) as f64) * span;
            let sum: f64 = vals.iter().map(|v| (-0.5 * ((x - v) / bw).powi(2)).exp()).sum();
            let d = sum / (vals.len().max(1) as f64 * bw);
            dmax = dmax.max(d);
            dens.push(d);
        }
        let mut poly = vec![(pad_l, base_y)];
        for (i, d) in dens.iter().enumerate() {
            let px = pad_l + (i as f64 / (n_pts - 1) as f64) * pw;
            let py = base_y - (d / dmax) * max_h;
            poly.push((px, py));
        }
        poly.push((pad_l + pw, base_y));
        let col = pal_color(palette, gi);
        scene.shapes.push(Shape::Polygon {
            points: poly,
            fill: col.clone(),
            opacity: if ridge { 0.55 } else { 0.35 },
            stroke: Some((col, 1.8)),
        });
        if ridge {
            scene.shapes.push(Shape::Text {
                x: pad_l - 8.0,
                y: base_y - 4.0,
                text: label.clone(),
                size: 10.5,
                color: fg.clone(),
                anchor: Anchor::End,
                rotate: 0.0,
                bold: false,
            });
        }
    }
    scene.shapes.push(Shape::Line {
        points: vec![(pad_l, pad_t + ph), (pad_l + pw, pad_t + ph)],
        stroke: grid,
        width: 1.2,
        opacity: 1.0,
    });
    scene.shapes.push(Shape::Text {
        x: pad_l + pw / 2.0,
        y: 326.0,
        text: t.axis_label(y),
        size: 11.0,
        color: fg,
        anchor: Anchor::Middle,
        rotate: 0.0,
        bold: false,
    });
    Ok(scene)
}

fn render_qq(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let y = view.y.as_deref().ok_or("choose a measure")?;
    let mut vals: Vec<f64> = t.values(y).map_err(|e| e.to_string())?.into_iter().flatten().filter(|v| v.is_finite()).collect();
    if vals.len() < 3 {
        return Err("need at least 3 finite values".into());
    }
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len();
    let mean = vals.iter().sum::<f64>() / n as f64;
    let sd = (vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64).sqrt().max(1e-9);
    let (mut scene, fg, grid) = base_scene(dark, 640.0, 340.0);
    let (pad_l, pad_r, pad_t, pad_b) = (64.0, 28.0, 24.0, 40.0);
    let (pw, ph) = (640.0 - pad_l - pad_r, 340.0 - pad_t - pad_b);
    scene.shapes.push(Shape::Line {
        points: vec![(pad_l, pad_t + ph), (pad_l + pw, pad_t)],
        stroke: grid,
        width: 1.4,
        opacity: 0.85,
    });
    let col = pal_color(palette, 0);
    for (i, v) in vals.iter().enumerate() {
        let p = (i as f64 + 0.5) / n as f64;
        // Approximate inverse normal quantile (Beasley-Springer-Moro style logit approx)
        let q = ((p / (1.0 - p)).ln() * 0.588).clamp(-3.0, 3.0);
        let z = ((v - mean) / sd).clamp(-3.0, 3.0);
        let px = pad_l + ((q + 3.0) / 6.0) * pw;
        let py = pad_t + (1.0 - (z + 3.0) / 6.0) * ph;
        scene.shapes.push(Shape::Circle { cx: px, cy: py, r: 3.0, fill: col.clone(), opacity: 0.85 });
    }
    scene.shapes.push(Shape::Text {
        x: pad_l + pw / 2.0,
        y: 326.0,
        text: format!("Theoretical normal quantiles vs {y}"),
        size: 11.0,
        color: fg,
        anchor: Anchor::Middle,
        rotate: 0.0,
        bold: false,
    });
    Ok(scene)
}

fn render_matrix(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let cols = numeric_cols(view, t);
    if cols.len() < 2 {
        return Err("need at least 2 numeric columns".into());
    }
    let cols: Vec<String> = cols.into_iter().take(8).collect();
    let series: Vec<Vec<f64>> = cols
        .iter()
        .map(|c| t.values(c).unwrap_or_default().into_iter().map(|v| v.unwrap_or(0.0)).collect())
        .collect();
    let k = cols.len();
    let (mut scene, fg, _) = base_scene(dark, 640.0, 340.0);
    let (pad_l, pad_t): (f64, f64) = (110.0, 26.0);
    let side = (340.0_f64 - pad_t - 48.0).min(640.0_f64 - pad_l - 30.0) / k as f64;
    let pos_col = pal_color(palette, 0);
    let neg_col = pal_color(palette, 2);

    for i in 0..k {
        for j in 0..k {
            let r = pearson(&series[i], &series[j]);
            let fill = if r >= 0.0 { pos_col.clone() } else { neg_col.clone() };
            let x = pad_l + j as f64 * side;
            let y = pad_t + i as f64 * side;
            if view.kind == StatPlotKind::Correlogram {
                scene.shapes.push(Shape::Circle {
                    cx: x + side * 0.5,
                    cy: y + side * 0.5,
                    r: (side * 0.42 * r.abs()).max(3.0),
                    fill,
                    opacity: 0.85,
                });
            } else {
                scene.shapes.push(Shape::Rect {
                    x: x + 1.5,
                    y: y + 1.5,
                    width: side - 3.0,
                    height: side - 3.0,
                    fill,
                    opacity: 0.15 + 0.8 * r.abs(),
                    stroke: None,
                });
            }
        }
        scene.shapes.push(Shape::Text {
            x: pad_l - 8.0,
            y: pad_t + (i as f64 + 0.6) * side,
            text: cols[i].clone(),
            size: 10.0,
            color: fg.clone(),
            anchor: Anchor::End,
            rotate: 0.0,
            bold: false,
        });
    }
    Ok(scene)
}

fn render_density_2d(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let x_col = view.x.as_deref().ok_or("choose X")?;
    let y_col = view.y.as_deref().ok_or("choose Y")?;
    let xs = t.values(x_col).map_err(|e| e.to_string())?;
    let ys = t.values(y_col).map_err(|e| e.to_string())?;
    let pts: Vec<(f64, f64)> = xs.into_iter().zip(ys).filter_map(|(a, b)| Some((a?, b?))).collect();
    if pts.is_empty() {
        return Err("no finite pairs".into());
    }
    let bins = view.bins.clamp(6, 28);
    let x0 = pts.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
    let x1 = pts.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max).max(x0 + 1e-6);
    let y0 = pts.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let y1 = pts.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max).max(y0 + 1e-6);
    let mut grid_c = vec![vec![0usize; bins]; bins];
    let mut max_c = 1usize;
    for (x, y) in pts {
        let bx = (((x - x0) / (x1 - x0)) * (bins - 1) as f64).round() as usize;
        let by = (((y - y0) / (y1 - y0)) * (bins - 1) as f64).round() as usize;
        grid_c[by][bx] += 1;
        max_c = max_c.max(grid_c[by][bx]);
    }
    let (mut scene, fg, _) = base_scene(dark, 640.0, 340.0);
    let (pad_l, pad_t, pw, ph) = (56.0, 20.0, 550.0, 275.0);
    let (cw, ch) = (pw / bins as f64, ph / bins as f64);
    let col = pal_color(palette, 0);
    for r in 0..bins {
        for c in 0..bins {
            let cnt = grid_c[r][c];
            if cnt == 0 {
                continue;
            }
            scene.shapes.push(Shape::Rect {
                x: pad_l + c as f64 * cw,
                y: pad_t + (bins - 1 - r) as f64 * ch,
                width: cw - 1.0,
                height: ch - 1.0,
                fill: col.clone(),
                opacity: 0.15 + 0.85 * (cnt as f64 / max_c as f64),
                stroke: None,
            });
        }
    }
    scene.shapes.push(Shape::Text {
        x: pad_l + pw / 2.0,
        y: 324.0,
        text: format!("{x_col} vs {y_col} (2D density)"),
        size: 11.0,
        color: fg,
        anchor: Anchor::Middle,
        rotate: 0.0,
        bold: false,
    });
    Ok(scene)
}

fn render_lollipop(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let y = view.y.as_deref().ok_or("choose a measure")?;
    let mut groups = group_means(t, y, view.groups.as_deref());
    if groups.is_empty() {
        return Err("no data".into());
    }
    groups.sort_by(|a, b| b.1.total_cmp(&a.1));
    let max_v = groups.iter().map(|g| g.1.abs()).fold(1e-6_f64, f64::max);
    let (mut scene, fg, grid) = base_scene(dark, 640.0, 340.0);
    let (pad_l, pad_t, pw, ph) = (110.0, 28.0, 490.0, 270.0);
    let step = ph / groups.len().max(1) as f64;
    scene.shapes.push(Shape::Line { points: vec![(pad_l, pad_t), (pad_l, pad_t + ph)], stroke: grid, width: 1.3, opacity: 1.0 });
    for (i, (lbl, m, _)) in groups.iter().enumerate() {
        let cy = pad_t + (i as f64 + 0.5) * step;
        let x2 = pad_l + (m.abs() / max_v) * pw * 0.9;
        let col = pal_color(palette, i);
        scene.shapes.push(Shape::Line { points: vec![(pad_l, cy), (x2, cy)], stroke: col.clone(), width: 2.2, opacity: 0.85 });
        scene.shapes.push(Shape::Circle { cx: x2, cy, r: 6.0, fill: col, opacity: 1.0 });
        scene.shapes.push(Shape::Text { x: pad_l - 10.0, y: cy + 4.0, text: lbl.clone(), size: 11.0, color: fg.clone(), anchor: Anchor::End, rotate: 0.0, bold: false });
    }
    Ok(scene)
}

fn render_radar(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let cols = numeric_cols(view, t);
    if cols.len() < 3 {
        return Err("Radar needs at least 3 numeric columns".into());
    }
    let cols: Vec<String> = cols.into_iter().take(7).collect();
    let (mut scene, fg, grid) = base_scene(dark, 640.0, 340.0);
    let (cx, cy, rad) = (320.0, 175.0, 120.0);
    let k = cols.len();
    for ring in [0.33, 0.66, 1.0] {
        let pts: Vec<(f64, f64)> = (0..=k)
            .map(|i| {
                let a = -PI / 2.0 + 2.0 * PI * (i % k) as f64 / k as f64;
                (cx + a.cos() * rad * ring, cy + a.sin() * rad * ring)
            })
            .collect();
        scene.shapes.push(Shape::Line { points: pts, stroke: grid.clone(), width: 1.0, opacity: 0.7 });
    }
    let mut means = Vec::new();
    for (i, c) in cols.iter().enumerate() {
        let vals: Vec<f64> = t.values(c).unwrap_or_default().into_iter().flatten().collect();
        let lo = vals.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max).max(lo + 1e-6);
        let m = vals.iter().sum::<f64>() / vals.len().max(1) as f64;
        means.push(((m - lo) / (hi - lo)).clamp(0.15, 1.0));
        let a = -PI / 2.0 + 2.0 * PI * i as f64 / k as f64;
        scene.shapes.push(Shape::Text {
            x: cx + a.cos() * (rad + 18.0),
            y: cy + a.sin() * (rad + 18.0),
            text: c.clone(),
            size: 10.5,
            color: fg.clone(),
            anchor: Anchor::Middle,
            rotate: 0.0,
            bold: false,
        });
    }
    let poly: Vec<(f64, f64)> = means
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let a = -PI / 2.0 + 2.0 * PI * i as f64 / k as f64;
            (cx + a.cos() * rad * r, cy + a.sin() * rad * r)
        })
        .collect();
    let col = pal_color(palette, 0);
    scene.shapes.push(Shape::Polygon { points: poly, fill: col.clone(), opacity: 0.3, stroke: Some((col, 2.2)) });
    Ok(scene)
}

fn render_parallel(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let cols = numeric_cols(view, t);
    if cols.len() < 2 {
        return Err("Parallel coordinates need 2+ numeric columns".into());
    }
    let cols: Vec<String> = cols.into_iter().take(6).collect();
    let (mut scene, fg, grid) = base_scene(dark, 640.0, 340.0);
    let (pad_l, pad_r, pad_t, pad_b) = (48.0, 48.0, 26.0, 42.0);
    let (pw, ph) = (640.0 - pad_l - pad_r, 340.0 - pad_t - pad_b);
    let k = cols.len();
    let mut series = Vec::new();
    let mut bounds = Vec::new();
    for (i, c) in cols.iter().enumerate() {
        let vals = t.values(c).unwrap_or_default();
        let lo = vals.iter().flatten().copied().fold(f64::INFINITY, f64::min);
        let hi = vals.iter().flatten().copied().fold(f64::NEG_INFINITY, f64::max).max(lo + 1e-6);
        series.push(vals);
        bounds.push((lo, hi));
        let ax = pad_l + (i as f64 / (k - 1).max(1) as f64) * pw;
        scene.shapes.push(Shape::Line { points: vec![(ax, pad_t), (ax, pad_t + ph)], stroke: grid.clone(), width: 1.4, opacity: 1.0 });
        scene.shapes.push(Shape::Text { x: ax, y: 325.0, text: c.clone(), size: 10.0, color: fg.clone(), anchor: Anchor::Middle, rotate: 0.0, bold: false });
    }
    let rows = series[0].len().min(80);
    let labels = view.groups.as_deref().and_then(|g| t.labels(g).ok()).unwrap_or_else(|| vec!["all".into(); rows]);
    let mut cats = Vec::new();
    for r in 0..rows {
        let lbl = labels.get(r).cloned().unwrap_or_default();
        let ci = if let Some(p) = cats.iter().position(|c| c == &lbl) { p } else { cats.push(lbl); cats.len() - 1 };
        let mut pts = Vec::new();
        for c in 0..k {
            if let Some(v) = series[c].get(r).copied().flatten() {
                let ax = pad_l + (c as f64 / (k - 1).max(1) as f64) * pw;
                let ay = pad_t + (1.0 - (v - bounds[c].0) / (bounds[c].1 - bounds[c].0)) * ph;
                pts.push((ax, ay));
            }
        }
        if pts.len() >= 2 {
            scene.shapes.push(Shape::Line { points: pts, stroke: pal_color(palette, ci), width: 1.1, opacity: 0.35 });
        }
    }
    Ok(scene)
}

fn render_circular_bar(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let y = view.y.as_deref().ok_or("choose a measure")?;
    let groups = group_means(t, y, view.groups.as_deref());
    if groups.is_empty() { return Err("no data".into()); }
    let max_v = groups.iter().map(|g| g.1.abs()).fold(1e-6_f64, f64::max);
    let (mut scene, fg, _) = base_scene(dark, 640.0, 340.0);
    let (cx, cy, r_in, r_out) = (320.0, 175.0, 42.0, 130.0);
    let n = groups.len();
    for (i, (lbl, m, _)) in groups.iter().enumerate() {
        let a0 = -PI / 2.0 + 2.0 * PI * (i as f64 + 0.1) / n as f64;
        let a1 = -PI / 2.0 + 2.0 * PI * (i as f64 + 0.9) / n as f64;
        let r = r_in + (m.abs() / max_v) * (r_out - r_in);
        let poly = vec![
            (cx + a0.cos() * r_in, cy + a0.sin() * r_in),
            (cx + a0.cos() * r, cy + a0.sin() * r),
            (cx + a1.cos() * r, cy + a1.sin() * r),
            (cx + a1.cos() * r_in, cy + a1.sin() * r_in),
        ];
        scene.shapes.push(Shape::Polygon { points: poly, fill: pal_color(palette, i), opacity: 0.82, stroke: None });
        let am = (a0 + a1) * 0.5;
        scene.shapes.push(Shape::Text { x: cx + am.cos() * (r + 14.0), y: cy + am.sin() * (r + 14.0), text: lbl.clone(), size: 10.0, color: fg.clone(), anchor: Anchor::Middle, rotate: 0.0, bold: false });
    }
    Ok(scene)
}

fn render_wordcloud(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let y = view.y.as_deref().ok_or("choose weight measure")?;
    let groups = group_means(t, y, view.groups.as_deref());
    if groups.is_empty() { return Err("no categories".into()); }
    let max_v = groups.iter().map(|g| g.1.abs()).fold(1e-6_f64, f64::max);
    let (mut scene, _, _) = base_scene(dark, 640.0, 340.0);
    for (i, (lbl, m, _)) in groups.iter().enumerate() {
        let a = i as f64 * 2.1;
        let r = 18.0 + (i as f64) * 26.0;
        let sz = 14.0 + 24.0 * (m.abs() / max_v);
        scene.shapes.push(Shape::Text {
            x: 320.0 + a.cos() * r * 1.4,
            y: 175.0 + a.sin() * r * 0.65,
            text: lbl.clone(),
            size: sz,
            color: pal_color(palette, i),
            anchor: Anchor::Middle,
            rotate: 0.0,
            bold: true,
        });
    }
    Ok(scene)
}

fn render_grouped_stacked_bar(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let cols = numeric_cols(view, t);
    let cols: Vec<String> = cols.into_iter().take(4).collect();
    if cols.is_empty() { return Err("no numeric columns".into()); }
    let first = group_means(t, &cols[0], view.groups.as_deref());
    if first.is_empty() { return Err("no groups".into()); }
    let (mut scene, fg, grid) = base_scene(dark, 640.0, 340.0);
    let (pad_l, pad_t, pw, ph) = (64.0, 24.0, 540.0, 265.0);
    let all_means: Vec<Vec<(String, f64, Vec<f64>)>> = cols.iter().map(|c| group_means(t, c, view.groups.as_deref())).collect();
    let max_v = if view.stacked {
        (0..first.len()).map(|gi| all_means.iter().map(|m| m.get(gi).map(|x| x.1.abs()).unwrap_or(0.0)).sum::<f64>()).fold(1e-6_f64, f64::max)
    } else {
        all_means.iter().flat_map(|m| m.iter().map(|x| x.1.abs())).fold(1e-6_f64, f64::max)
    };
    let slot = pw / first.len().max(1) as f64;
    for (gi, (lbl, _, _)) in first.iter().enumerate() {
        let mut y_acc = pad_t + ph;
        for (ci, series) in all_means.iter().enumerate() {
            let v = series.get(gi).map(|x| x.1.abs()).unwrap_or(0.0);
            let h = (v / max_v) * ph * 0.9;
            if view.stacked {
                y_acc -= h;
                scene.shapes.push(Shape::Rect { x: pad_l + gi as f64 * slot + slot * 0.2, y: y_acc, width: slot * 0.6, height: h, fill: pal_color(palette, ci), opacity: 0.85, stroke: None });
            } else {
                let bw = (slot * 0.72) / cols.len().max(1) as f64;
                scene.shapes.push(Shape::Rect { x: pad_l + gi as f64 * slot + slot * 0.14 + ci as f64 * bw, y: pad_t + ph - h, width: bw - 2.0, height: h, fill: pal_color(palette, ci), opacity: 0.85, stroke: None });
            }
        }
        scene.shapes.push(Shape::Text { x: pad_l + (gi as f64 + 0.5) * slot, y: pad_t + ph + 18.0, text: lbl.clone(), size: 10.5, color: fg.clone(), anchor: Anchor::Middle, rotate: 0.0, bold: false });
    }
    scene.shapes.push(Shape::Line { points: vec![(pad_l, pad_t + ph), (pad_l + pw, pad_t + ph)], stroke: grid, width: 1.2, opacity: 1.0 });
    Ok(scene)
}

fn render_pie_or_doughnut(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let y = view.y.as_deref().ok_or("choose a measure")?;
    let groups = group_means(t, y, view.groups.as_deref());
    let total: f64 = groups.iter().map(|g| g.1.abs()).sum::<f64>().max(1e-6);
    let (mut scene, fg, _) = base_scene(dark, 640.0, 340.0);
    let (cx, cy, r_out) = (290.0, 172.0, 118.0);
    let r_in = if view.kind == StatPlotKind::Doughnut { 62.0 } else { 0.0 };
    let mut ang = -PI / 2.0;
    for (i, (lbl, m, _)) in groups.iter().enumerate() {
        let sweep = 2.0 * PI * (m.abs() / total);
        let segs = 24usize;
        let mut poly = Vec::new();
        for s in 0..=segs {
            let a = ang + sweep * (s as f64 / segs as f64);
            poly.push((cx + a.cos() * r_out, cy + a.sin() * r_out));
        }
        if r_in > 0.0 {
            for s in (0..=segs).rev() {
                let a = ang + sweep * (s as f64 / segs as f64);
                poly.push((cx + a.cos() * r_in, cy + a.sin() * r_in));
            }
        } else {
            poly.push((cx, cy));
        }
        let col = pal_color(palette, i);
        scene.shapes.push(Shape::Polygon { points: poly, fill: col.clone(), opacity: 0.88, stroke: None });
        // Legend item on right
        let ly = 70.0 + i as f64 * 22.0;
        scene.shapes.push(Shape::Rect { x: 455.0, y: ly - 9.0, width: 12.0, height: 12.0, fill: col, opacity: 0.9, stroke: None });
        scene.shapes.push(Shape::Text { x: 474.0, y: ly + 1.0, text: format!("{lbl} ({:.0}%)", 100.0 * m.abs() / total), size: 11.0, color: fg.clone(), anchor: Anchor::Start, rotate: 0.0, bold: false });
        ang += sweep;
    }
    Ok(scene)
}

fn render_treemap(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let y = view.y.as_deref().ok_or("choose a measure")?;
    let groups = group_means(t, y, view.groups.as_deref());
    let total: f64 = groups.iter().map(|g| g.1.abs()).sum::<f64>().max(1e-6);
    let (mut scene, fg, _) = base_scene(dark, 640.0, 340.0);
    let (mut x, y0, w_tot, h_tot) = (32.0, 26.0, 576.0, 286.0);
    for (i, (lbl, m, _)) in groups.iter().enumerate() {
        let w = (m.abs() / total) * w_tot;
        scene.shapes.push(Shape::Rect { x: x + 2.0, y: y0, width: (w - 4.0).max(8.0), height: h_tot, fill: pal_color(palette, i), opacity: 0.78, stroke: None });
        scene.shapes.push(Shape::Text { x: x + w * 0.5, y: y0 + h_tot * 0.5, text: lbl.clone(), size: 12.0, color: fg.clone(), anchor: Anchor::Middle, rotate: 0.0, bold: true });
        x += w;
    }
    Ok(scene)
}

fn render_waffle(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let y = view.y.as_deref().ok_or("choose a measure")?;
    let groups = group_means(t, y, view.groups.as_deref());
    let total: f64 = groups.iter().map(|g| g.1.abs()).sum::<f64>().max(1e-6);
    let (mut scene, fg, _) = base_scene(dark, 640.0, 340.0);
    let mut cells = Vec::with_capacity(100);
    for (i, (_, m, _)) in groups.iter().enumerate() {
        let cnt = ((m.abs() / total) * 100.0).round() as usize;
        for _ in 0..cnt {
            if cells.len() < 100 { cells.push(i); }
        }
    }
    while cells.len() < 100 { cells.push(groups.len().saturating_sub(1)); }
    let (ox, oy, cell) = (120.0, 38.0, 26.0);
    for (idx, ci) in cells.into_iter().enumerate() {
        let (r, c) = (idx / 10, idx % 10);
        scene.shapes.push(Shape::Rect { x: ox + c as f64 * cell, y: oy + (9 - r) as f64 * cell, width: cell - 4.0, height: cell - 4.0, fill: pal_color(palette, ci), opacity: 0.88, stroke: None });
    }
    for (i, (lbl, _, _)) in groups.iter().enumerate() {
        let ly = 70.0 + i as f64 * 22.0;
        scene.shapes.push(Shape::Rect { x: 420.0, y: ly - 9.0, width: 12.0, height: 12.0, fill: pal_color(palette, i), opacity: 0.9, stroke: None });
        scene.shapes.push(Shape::Text { x: 438.0, y: ly + 1.0, text: lbl.clone(), size: 11.0, color: fg.clone(), anchor: Anchor::Start, rotate: 0.0, bold: false });
    }
    Ok(scene)
}

fn render_circular_packing(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let y = view.y.as_deref().ok_or("choose a measure")?;
    let groups = group_means(t, y, view.groups.as_deref());
    let max_v = groups.iter().map(|g| g.1.abs()).fold(1e-6_f64, f64::max);
    let (mut scene, fg, _) = base_scene(dark, 640.0, 340.0);
    let n = groups.len().max(1);
    let step = 500.0 / n as f64;
    for (i, (lbl, m, _)) in groups.iter().enumerate() {
        let r = 24.0 + 48.0 * (m.abs() / max_v).sqrt();
        let cx = 90.0 + (i as f64 + 0.5) * step;
        let cy = 170.0 + if i % 2 == 0 { -18.0 } else { 18.0 };
        scene.shapes.push(Shape::Circle { cx, cy, r, fill: pal_color(palette, i), opacity: 0.72 });
        scene.shapes.push(Shape::Text { x: cx, y: cy + 4.0, text: lbl.clone(), size: 11.0, color: fg.clone(), anchor: Anchor::Middle, rotate: 0.0, bold: true });
    }
    Ok(scene)
}

fn render_dendrogram(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let cols = numeric_cols(view, t);
    if cols.len() < 2 { return Err("Dendrogram needs 2+ numeric columns".into()); }
    let (mut scene, fg, _) = base_scene(dark, 640.0, 340.0);
    let n = cols.len().min(8);
    let step = 520.0 / n.max(1) as f64;
    let col = pal_color(palette, 0);
    let mut xs: Vec<f64> = (0..n).map(|i| 60.0 + (i as f64 + 0.5) * step).collect();
    for (i, c) in cols.iter().take(n).enumerate() {
        scene.shapes.push(Shape::Text { x: xs[i], y: 318.0, text: c.clone(), size: 10.5, color: fg.clone(), anchor: Anchor::Middle, rotate: 0.0, bold: false });
    }
    let mut y = 292.0;
    let mut level = 0;
    while xs.len() > 1 {
        let mut next = Vec::new();
        let ny = y - 48.0 - level as f64 * 12.0;
        let mut i = 0;
        while i + 1 < xs.len() {
            let (a, b) = (xs[i], xs[i + 1]);
            scene.shapes.push(Shape::Line { points: vec![(a, y), (a, ny), (b, ny), (b, y)], stroke: col.clone(), width: 1.8, opacity: 0.9 });
            next.push((a + b) * 0.5);
            i += 2;
        }
        if i < xs.len() {
            scene.shapes.push(Shape::Line { points: vec![(xs[i], y), (xs[i], ny)], stroke: col.clone(), width: 1.8, opacity: 0.9 });
            next.push(xs[i]);
        }
        xs = next;
        y = ny;
        level += 1;
    }
    Ok(scene)
}

fn render_area_family(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let cols = numeric_cols(view, t);
    let cols: Vec<String> = if view.kind == StatPlotKind::Area {
        view.y.clone().into_iter().collect()
    } else {
        cols.into_iter().take(4).collect()
    };
    if cols.is_empty() { return Err("no numeric series".into()); }
    let (mut scene, fg, grid) = base_scene(dark, 640.0, 340.0);
    let (pad_l, pad_t, pw, ph) = (56.0, 24.0, 550.0, 265.0);
    let series: Vec<Vec<f64>> = cols.iter().map(|c| t.values(c).unwrap_or_default().into_iter().map(|v| v.unwrap_or(0.0).max(0.0)).take(60).collect()).collect();
    let n = series[0].len().max(2);
    let mut acc = vec![0.0_f64; n];
    let mut totals = vec![0.0_f64; n];
    for s in &series {
        for i in 0..n.min(s.len()) { totals[i] += s[i]; }
    }
    let max_t = totals.iter().copied().fold(1e-6_f64, f64::max);
    let stream = view.kind == StatPlotKind::Streamchart;
    for (si, s) in series.iter().enumerate() {
        let mut poly = Vec::new();
        for i in 0..n.min(s.len()) {
            let px = pad_l + (i as f64 / (n - 1) as f64) * pw;
            let off = if stream { (max_t - totals[i]) * 0.5 } else { 0.0 };
            let py = pad_t + ph - ((acc[i] + s[i] + off) / max_t) * ph;
            poly.push((px, py));
        }
        for i in (0..n.min(s.len())).rev() {
            let px = pad_l + (i as f64 / (n - 1) as f64) * pw;
            let off = if stream { (max_t - totals[i]) * 0.5 } else { 0.0 };
            let py = pad_t + ph - ((acc[i] + off) / max_t) * ph;
            poly.push((px, py));
            acc[i] += s[i];
        }
        let col = pal_color(palette, si);
        scene.shapes.push(Shape::Polygon { points: poly, fill: col.clone(), opacity: 0.65, stroke: Some((col, 1.4)) });
    }
    scene.shapes.push(Shape::Line { points: vec![(pad_l, pad_t + ph), (pad_l + pw, pad_t + ph)], stroke: grid, width: 1.2, opacity: 1.0 });
    scene.shapes.push(Shape::Text { x: pad_l + pw / 2.0, y: 325.0, text: view.kind.label().into(), size: 11.0, color: fg, anchor: Anchor::Middle, rotate: 0.0, bold: false });
    Ok(scene)
}

fn render_flow_family(view: &StatViewDoc, t: &Table, dark: bool, palette: &[String]) -> Result<Scene, String> {
    let cols = numeric_cols(view, t);
    let k = cols.len().clamp(3, 6);
    let cols: Vec<String> = cols.into_iter().take(k).collect();
    let series: Vec<Vec<f64>> = cols.iter().map(|c| t.values(c).unwrap_or_default().into_iter().map(|v| v.unwrap_or(0.0)).collect()).collect();
    let (mut scene, fg, _) = base_scene(dark, 640.0, 340.0);

    match view.kind {
        StatPlotKind::Arc => {
            let step = 520.0 / k.max(1) as f64;
            let y0 = 265.0;
            for i in 0..k {
                let xi = 60.0 + (i as f64 + 0.5) * step;
                for j in (i + 1)..k {
                    let r = pearson(&series[i], &series[j]).abs();
                    if r < 0.2 { continue; }
                    let xj = 60.0 + (j as f64 + 0.5) * step;
                    let mx = (xi + xj) * 0.5;
                    let rad = (xj - xi) * 0.5;
                    let pts: Vec<(f64, f64)> = (0..=20).map(|s| {
                        let a = PI * (s as f64 / 20.0);
                        (mx - a.cos() * rad, y0 - a.sin() * rad * 0.72)
                    }).collect();
                    scene.shapes.push(Shape::Line { points: pts, stroke: pal_color(palette, i), width: 1.0 + r * 3.0, opacity: 0.65 });
                }
                scene.shapes.push(Shape::Circle { cx: xi, cy: y0, r: 7.0, fill: pal_color(palette, i), opacity: 0.95 });
                scene.shapes.push(Shape::Text { x: xi, y: y0 + 22.0, text: cols[i].clone(), size: 10.5, color: fg.clone(), anchor: Anchor::Middle, rotate: 0.0, bold: false });
            }
        }
        StatPlotKind::Sankey => {
            let (x_l, x_r) = (140.0, 500.0);
            let step = 250.0 / k.max(1) as f64;
            for i in 0..k {
                let yi = 50.0 + (i as f64 + 0.5) * step;
                scene.shapes.push(Shape::Rect { x: x_l - 12.0, y: yi - 14.0, width: 14.0, height: 28.0, fill: pal_color(palette, i), opacity: 0.9, stroke: None });
                scene.shapes.push(Shape::Rect { x: x_r, y: yi - 14.0, width: 14.0, height: 28.0, fill: pal_color(palette, i), opacity: 0.9, stroke: None });
                scene.shapes.push(Shape::Text { x: x_l - 18.0, y: yi + 4.0, text: cols[i].clone(), size: 10.5, color: fg.clone(), anchor: Anchor::End, rotate: 0.0, bold: false });
                for j in 0..k {
                    if i == j { continue; }
                    let r = pearson(&series[i], &series[j]).abs();
                    if r < 0.35 { continue; }
                    let yj = 50.0 + (j as f64 + 0.5) * step;
                    scene.shapes.push(Shape::Line { points: vec![(x_l + 2.0, yi), (320.0, (yi + yj) * 0.5), (x_r, yj)], stroke: pal_color(palette, i), width: 2.0 + r * 7.0, opacity: 0.35 });
                }
            }
        }
        _ => {
            // Chord / Network / EdgeBundling circular layout
            let (cx, cy, rad) = (320.0, 172.0, 112.0);
            let coords: Vec<(f64, f64)> = (0..k).map(|i| {
                let a = -PI / 2.0 + 2.0 * PI * i as f64 / k as f64;
                (cx + a.cos() * rad, cy + a.sin() * rad)
            }).collect();
            for i in 0..k {
                for j in (i + 1)..k {
                    let r = pearson(&series[i], &series[j]).abs();
                    if r < 0.2 { continue; }
                    let pull = if view.kind == StatPlotKind::EdgeBundling { 0.82 } else { 0.45 };
                    let mx = cx + ((coords[i].0 + coords[j].0) * 0.5 - cx) * (1.0 - pull);
                    let my = cy + ((coords[i].1 + coords[j].1) * 0.5 - cy) * (1.0 - pull);
                    scene.shapes.push(Shape::Line { points: vec![coords[i], (mx, my), coords[j]], stroke: pal_color(palette, i), width: 1.0 + r * 3.5, opacity: 0.55 });
                }
            }
            for i in 0..k {
                let (nx, ny) = coords[i];
                scene.shapes.push(Shape::Circle { cx: nx, cy: ny, r: 9.0, fill: pal_color(palette, i), opacity: 0.95 });
                let a = -PI / 2.0 + 2.0 * PI * i as f64 / k as f64;
                scene.shapes.push(Shape::Text { x: cx + a.cos() * (rad + 22.0), y: cy + a.sin() * (rad + 22.0), text: cols[i].clone(), size: 10.5, color: fg.clone(), anchor: Anchor::Middle, rotate: 0.0, bold: false });
            }
        }
    }
    Ok(scene)
}
