use garnish_core::{ColumnData, Table};

use super::*;
use crate::scene::Shape;
use crate::theme::Theme;

fn data() -> Table {
    let n = 24;
    let g: Vec<String> = (0..n).map(|i| ["wt", "ko", "het"][i % 3].to_string()).collect();
    let dst: Vec<String> = (0..n).map(|i| ["cortex", "striatum"][i % 2].to_string()).collect();
    let a: Vec<f64> = (0..n).map(|i| i as f64 + 1.0).collect();
    let b: Vec<f64> = (0..n).map(|i| 2.0 * i as f64 + ((i * 7) % 5) as f64).collect();
    let c: Vec<f64> = (0..n).map(|i| 30.0 - i as f64 + ((i * 3) % 4) as f64).collect();
    let d: Vec<f64> = (0..n).map(|i| ((i * 13) % 11) as f64).collect();
    Table::from_columns(vec![
        ("genotype", ColumnData::Text(g)),
        ("region", ColumnData::Text(dst)),
        ("a", ColumnData::F64(a)),
        ("b", ColumnData::F64(b)),
        ("c", ColumnData::F64(c)),
        ("d", ColumnData::F64(d)),
    ])
    .unwrap()
}

fn chart(kind: ChartKind) -> Chart {
    let mut c = Chart::new(kind);
    c.y = Some("a".into());
    c.group = Some("genotype".into());
    c.columns = ["a", "b", "c", "d"].map(String::from).to_vec();
    c.x = Some("b".into());
    c.z = Some("c".into());
    if matches!(kind, ChartKind::Sankey) {
        c.x = Some("genotype".into());
        c.group = Some("region".into());
    }
    c
}

#[test]
fn every_kind_draws_in_the_theme() {
    let t = data();
    for kind in ChartKind::ALL {
        let mut c = chart(kind);
        c.theme = ThemeName::Dark;
        let scene = render(&c, &t).unwrap_or_else(|e| panic!("{kind:?}: {e}"));
        // At least one shape per genotype (a word cloud is just its three words)
        assert!(scene.shapes.len() >= 3, "{kind:?} drew {} shapes", scene.shapes.len());
        assert_eq!(scene.background, Theme::named(ThemeName::Dark).background, "{kind:?}");
        let svg = render_svg(&c, &t).unwrap();
        assert!(svg.starts_with("<svg"), "{kind:?}");
    }
}

#[test]
fn the_style_and_palette_are_used() {
    let mut c = chart(ChartKind::Pie);
    c.style.background = Some("#123456".into());
    c.style.font_family = Some("Georgia".into());
    c.palette = vec!["#ff0000".into(), "#00ff00".into(), "#0000ff".into()];
    let s = render(&c, &data()).unwrap();
    assert_eq!((s.background.as_str(), s.font_family.as_str()), ("#123456", "Georgia"));
    let fills: Vec<&str> = s
        .shapes
        .iter()
        .filter_map(|sh| if let Shape::Polygon { fill, .. } = sh { Some(fill.as_str()) } else { None })
        .collect();
    assert_eq!(fills, ["#ff0000", "#00ff00", "#0000ff"]);
}

#[test]
fn missing_values_are_left_out_not_zero() {
    // r of the complete rows is exactly 1; reading the gap as 0 would lower it
    let t = Table::from_columns(vec![
        ("p", ColumnData::F64(vec![1.0, 2.0, 3.0, 4.0, f64::NAN])),
        ("q", ColumnData::F64(vec![2.0, 4.0, 6.0, 8.0, 5.0])),
    ])
    .unwrap();
    let m = data::correlation_matrix(&t, &["p".into(), "q".into()]).unwrap();
    assert!((m[0][1].unwrap() - 1.0).abs() < 1e-12);
}

#[test]
fn shares_are_sums_or_counts() {
    let t = data();
    let mut c = chart(ChartKind::Pie);
    let sums = data::shares(&c, &t).unwrap();
    // a = 1..=24; wt takes rows 0, 3, 6, …: 1 + 4 + … + 22
    assert_eq!(sums[0], ("wt".into(), (0..8).map(|k| 1.0 + 3.0 * k as f64).sum()));
    c.y = None;
    assert_eq!(data::shares(&c, &t).unwrap()[1], ("ko".into(), 8.0));
}

#[test]
fn waffle_cells_add_to_100() {
    let cells = whole::percent_cells(&[1.0, 1.0, 1.0]);
    assert_eq!(cells.iter().sum::<usize>(), 100);
    assert_eq!(cells, [34, 33, 33]);
}

#[test]
fn treemap_areas_are_the_parts() {
    let sizes = [6.0, 6.0, 4.0, 3.0, 2.0, 2.0, 1.0];
    let rects = whole::squarify(&sizes, whole::Rect { x: 0.0, y: 0.0, w: 6.0, h: 4.0 });
    for (r, s) in rects.iter().zip(sizes) {
        assert!((r.w * r.h - s).abs() < 1e-9);
    }
}

#[test]
fn packed_circles_do_not_overlap() {
    let c = whole::pack(&[3.0, 2.0, 2.0, 1.0, 1.0, 0.5]);
    for i in 0..c.len() {
        for j in (i + 1)..c.len() {
            let d = ((c[i].0 - c[j].0).powi(2) + (c[i].1 - c[j].1).powi(2)).sqrt();
            assert!(d >= c[i].2 + c[j].2 - 1e-9);
        }
    }
}

#[test]
fn qq_points_match_r_qqnorm() {
    // R: qqnorm(c(3, 1, 2))$x = −0.8694238, 0, 0.8694238 (sorted): ppoints(3) = 0.1923, 0.5, 0.8077
    let t = Table::from_columns(vec![("v", ColumnData::F64(vec![3.0, 1.0, 2.0]))]).unwrap();
    let mut c = Chart::new(ChartKind::Qq);
    c.y = Some("v".into());
    let s = distribution::qq(&c, &t).unwrap();
    let xs: Vec<f64> =
        s.shapes.iter().filter_map(|sh| if let Shape::Circle { cx, .. } = sh { Some(*cx) } else { None }).collect();
    assert_eq!(xs.len(), 3);
    // Symmetric about the middle point
    assert!(((xs[1] - xs[0]) - (xs[2] - xs[1])).abs() < 1e-9);
    assert!((garnish_ops::dist::z_quantile((1.0 - 0.375) / 3.25) + 0.869_423_8).abs() < 1e-6);
}

#[test]
fn sankey_needs_an_edge_list() {
    let mut c = chart(ChartKind::Sankey);
    c.x = None;
    assert!(render(&c, &data()).is_err());
}

#[test]
fn the_chart_round_trips_as_json() {
    let c = chart(ChartKind::Treemap);
    let back: Chart = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
    assert_eq!(back, c);
    let minimal: Chart = serde_json::from_str(r#"{"kind":"waffle"}"#).unwrap();
    assert_eq!(minimal, Chart::new(ChartKind::Waffle));
}
