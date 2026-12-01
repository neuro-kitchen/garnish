//! Every op the registry lists runs on a table made for it, on the CPU, and gives a table (or a
//! figure); clusters and reductions keep the table's rows.

use std::collections::BTreeMap;

use garnish_core::compute::ComputeTarget;
use garnish_core::{ColumnData, Table};
use garnish_operations::{OpOutput, defs, execute, guide};
use kitchen_contract::ParamValue;

/// 60 rows: 3 groups of 20 (`group`), 2 factors (`a`, `b`), subjects measured in 3 conditions,
/// paired columns, x and y, survival time and event, three numeric features.
fn table() -> Table {
    let mut seed = 7u64;
    let mut rnd = move || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 33) as f64) / (1u64 << 31) as f64
    };
    let n = 60;
    let group: Vec<String> = (0..n).map(|i| ["a", "b", "c"][i / 20].to_string()).collect();
    let value: Vec<f64> = (0..n).map(|i| (i / 20) as f64 * 1.5 + rnd() * 2.0).collect();
    let fa: Vec<String> = (0..n).map(|i| if i % 2 == 0 { "lo" } else { "hi" }.to_string()).collect();
    let fb: Vec<String> = (0..n).map(|i| if (i / 2) % 2 == 0 { "x" } else { "y" }.to_string()).collect();
    let subject: Vec<String> = (0..n).map(|i| format!("s{}", i % 20)).collect();
    let condition: Vec<String> = (0..n).map(|i| format!("c{}", i / 20)).collect();
    let before: Vec<f64> = (0..n).map(|_| 5.0 + rnd()).collect();
    let after: Vec<f64> = before.iter().map(|b| b + 0.5 + rnd() * 0.5).collect();
    let x: Vec<f64> = (0..n).map(|i| 0.5 + i as f64 / 6.0).collect();
    let y: Vec<f64> = x.iter().map(|x| 1.0 + 9.0 / (1.0 + (3.0 / x).powf(2.0)) + rnd() * 0.3).collect();
    let time: Vec<f64> = (0..n).map(|i| 1.0 + rnd() * 10.0 + if i < 30 { 0.0 } else { 4.0 }).collect();
    let event: Vec<f64> = (0..n).map(|i| if i % 5 == 0 { 0.0 } else { 1.0 }).collect();
    let arm: Vec<String> = (0..n).map(|i| if i < 30 { "drug" } else { "placebo" }.to_string()).collect();
    let f1: Vec<f64> = (0..n).map(|i| (i / 20) as f64 * 4.0 + rnd()).collect();
    let f2: Vec<f64> = (0..n).map(|i| ((i / 20) % 2) as f64 * 3.0 + rnd()).collect();
    let f3: Vec<f64> = (0..n).map(|_| rnd()).collect();
    let pairs = vec![
        ("group", ColumnData::Text(group)),
        ("value", ColumnData::F64(value)),
        ("factor_a", ColumnData::Text(fa)),
        ("factor_b", ColumnData::Text(fb)),
        ("subject", ColumnData::Text(subject)),
        ("condition", ColumnData::Text(condition)),
        ("before", ColumnData::F64(before)),
        ("after", ColumnData::F64(after)),
        ("x", ColumnData::F64(x)),
        ("y", ColumnData::F64(y)),
        ("time", ColumnData::F64(time)),
        ("event", ColumnData::F64(event)),
        ("arm", ColumnData::Text(arm)),
        ("f1", ColumnData::F64(f1)),
        ("f2", ColumnData::F64(f2)),
        ("f3", ColumnData::F64(f3)),
    ];
    Table::from_columns(pairs).unwrap()
}

fn params(id: &str) -> BTreeMap<String, ParamValue> {
    let text = |k: &str, v: &str| (k.to_string(), ParamValue::Text(v.into()));
    let mut p = BTreeMap::new();
    let mut set = |kv: (String, ParamValue)| {
        p.insert(kv.0, kv.1);
    };
    match id {
        "garnish:ttest" | "garnish:mann_whitney" | "garnish:ks_two" => {
            set(text("value", "time"));
            set(text("by", "arm"));
        }
        "garnish:log_rank" | "garnish:kaplan_meier" => set(text("by", "arm")),
        "garnish:plot" => set(text("spec", "")),
        "garnish:density_peaks" => {
            set(text("columns", "f1, f2, f3"));
            set(("cutoff".into(), ParamValue::Number(1.0)));
        }
        id if id.ends_with("means")
            || id.ends_with("gmm")
            || id.ends_with("hdbscan")
            || id.ends_with("kde_merge")
            || id.ends_with("pca")
            || id.ends_with("ica") =>
        {
            set(text("columns", "f1, f2, f3"))
        }
        _ => {}
    }
    p
}

#[test]
fn every_op_runs_and_clusters_keep_the_rows() {
    garnish_core::init();
    let target = ComputeTarget::from_env()
        .ok()
        .filter(|t| t.is_usable())
        .unwrap_or(ComputeTarget::Cpu);
    let t = table();
    let mut failed = Vec::new();
    for d in defs() {
        let id = d.spec.id.as_str();
        if id == "garnish:plot" {
            continue; // needs a figure spec; covered by garnish-plot's tests
        }
        assert!(!d.doc.trim().is_empty() && d.doc.starts_with("# "), "{id} has no explainer");
        match execute(id, &params(id), &t, target) {
            Ok(OpOutput::Table(out)) => {
                assert!(out.height() > 0, "{id}: empty result");
                if matches!(d.kind, garnish_operations::Kind::Cluster | garnish_operations::Kind::Reduce) {
                    assert_eq!(out.height(), t.height(), "{id} keeps the rows");
                }
            }
            Ok(OpOutput::Figure { .. }) => {}
            Err(e) => failed.push(format!("{id}: {e}")),
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

#[test]
fn the_guide_reads_the_data() {
    let t = table();
    let a = guide::assess(&t, "value", &["group"]);
    assert_eq!(a.normality.len(), 3);
    assert_eq!(a.min_n, 20);
    let m = guide::Mapping {
        y: Some(guide::Var { name: "value".into(), numeric: true, levels: 0 }),
        x: Some(guide::Var { name: "group".into(), numeric: false, levels: 3 }),
        ..Default::default()
    };
    let s = guide::suggest(&m, &a);
    assert!(s[0].primary && s[0].then.is_some());
}
