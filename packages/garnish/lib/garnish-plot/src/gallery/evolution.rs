//! Evolution: a measure along x as a filled area, several stacked, or a stream (stacked about
//! zero, the silhouette offset of Byron & Wattenberg 2008).

use garnish_core::Table;

use crate::error::{PlotError, PlotResult};
use crate::scene::{Scene, Shape};

use super::frame::Frame;
use super::{Chart, ChartKind, data};

/// The area kinds. Along `x` when the chart has one (rows sorted by it), else along the row
/// number. An area is the measure `y`; stacked areas and streams are the chosen `columns`, which
/// cannot be negative. Rows missing x or any series are left out.
pub fn area(chart: &Chart, table: &Table) -> PlotResult<Scene> {
    let single = chart.kind == ChartKind::Area;
    let cols: Vec<String> =
        if single { vec![chart.need_y(table)?.to_string()] } else { data::columns(chart, table, 1, 10)? };
    let x_col = chart.x.as_deref().filter(|x| table.has(x));
    let series: Vec<Vec<Option<f64>>> = cols.iter().map(|c| data::measure(table, c)).collect::<PlotResult<_>>()?;
    let xs: Vec<Option<f64>> = match x_col {
        Some(x) => data::measure(table, x)?,
        None => (0..table.height()).map(|i| Some(i as f64 + 1.0)).collect(),
    };
    // Complete rows, along x
    let mut rows: Vec<(f64, Vec<f64>)> = (0..xs.len())
        .filter_map(|r| Some((xs[r]?, series.iter().map(|s| s[r]).collect::<Option<Vec<f64>>>()?)))
        .collect();
    if rows.len() < 2 {
        return Err(PlotError::Figure("an area needs at least 2 complete rows".into()));
    }
    rows.sort_by(|a, b| a.0.total_cmp(&b.0));
    if !single && rows.iter().any(|r| r.1.iter().any(|v| *v < 0.0)) {
        return Err(PlotError::Figure("stacked series cannot be negative".into()));
    }
    let stream = chart.kind == ChartKind::Streamchart;
    // Each row's baseline: 0, or minus half its total (a stream)
    let base: Vec<f64> = rows.iter().map(|r| if stream { -r.1.iter().sum::<f64>() / 2.0 } else { 0.0 }).collect();
    let tops: Vec<f64> = rows.iter().zip(&base).map(|(r, b)| b + r.1.iter().sum::<f64>()).collect();

    let mut f = Frame::new(chart);
    let legend = !single;
    let area = f.area(chart, 72.0, 16.0, if legend { 140.0 } else { 24.0 }, 52.0);
    let sx = Frame::scale(rows.iter().map(|r| r.0), false, (area.left, area.right));
    let sy = Frame::scale(
        base.iter().chain(&tops).copied().chain(rows.iter().flat_map(|r| r.1.iter().copied())),
        !stream,
        (area.bottom, area.top),
    );
    let y_title = if single {
        table.axis_label(&cols[0])
    } else if stream {
        String::new()
    } else {
        "total".into()
    };
    f.y_axis(area, &sy, &y_title);
    let mut lower = base.clone();
    for (si, _) in cols.iter().enumerate() {
        let upper: Vec<f64> = rows.iter().zip(&lower).map(|(r, lo)| lo + r.1[si]).collect();
        let mut pts: Vec<(f64, f64)> = rows.iter().zip(&upper).map(|(r, u)| (sx.map(r.0), sy.map(*u))).collect();
        pts.extend(rows.iter().zip(&lower).rev().map(|(r, lo)| (sx.map(r.0), sy.map(*lo))));
        let col = f.color(si);
        let lw = f.line_width;
        f.push(Shape::Polygon {
            points: pts,
            fill: col.clone(),
            opacity: if single { 0.45 } else { 0.75 },
            stroke: Some((col, lw * 0.6)),
        });
        lower = upper;
    }
    let x_title = x_col.map(|x| table.axis_label(x)).unwrap_or_else(|| "row".into());
    f.x_axis(area, &sx, &x_title);
    if legend {
        f.legend(area.right + 16.0, area.top + f.size, &cols);
    }
    Ok(f.finish())
}
