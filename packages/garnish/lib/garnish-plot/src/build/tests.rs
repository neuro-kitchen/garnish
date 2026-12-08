use super::*;
use crate::builder::*;

fn data() -> Table {
    Table::from_columns(vec![
        ("condition", ColumnData::Text(["wt", "wt", "wt", "ko", "ko", "ko"].map(String::from).to_vec())),
        ("rate", ColumnData::F64(vec![1.0, 2.0, 3.0, 4.0, 6.0, 8.0])),
    ])
    .unwrap()
}

#[test]
fn summaries_are_the_analysis_own_numbers() {
    let fig = figure().aes(aes().x("condition").y("rate")) + geom_bar() + geom_errorbar();
    let built = build(&fig, &data()).unwrap();
    assert_eq!(built.x, XKind::Discrete(vec!["wt".into(), "ko".into()]));
    let bars = built.layer_table(0).unwrap();
    assert_eq!(bars.values("y").unwrap(), [Some(2.0), Some(6.0)]);
    // SEM of 1, 2, 3 is 1 / √3
    let low = bars.values("ymin").unwrap()[0].unwrap();
    assert!((low - (2.0 - 1.0 / 3f64.sqrt())).abs() < 1e-12);
    assert!(built.y_zero);
}

#[test]
fn jitter_is_the_same_every_time_and_boxes_have_five_numbers() {
    let fig = figure().aes(aes().x("condition").y("rate")) + geom_point().position(jitter(0.3)) + geom_boxplot();
    let (a, b) = (build(&fig, &data()).unwrap(), build(&fig, &data()).unwrap());
    assert_eq!(a.layers[0].marks, b.layers[0].marks);
    assert!(a.layers[0].marks.iter().all(|m| m.x_offset.abs() <= 0.15));
    let boxes = a.layer_table(1).unwrap();
    assert_eq!(boxes.values("median").unwrap(), [Some(2.0), Some(6.0)]);
}

#[test]
fn histograms_count_into_bins() {
    let fig = figure() + geom_histogram(2).aes(aes().x("rate"));
    let built = build(&fig, &data()).unwrap();
    let counts: f64 = built.layers[0].marks.iter().map(|m| m.y).sum();
    assert_eq!(counts, 6.0);
    assert_eq!(built.y_title, "count");
}
