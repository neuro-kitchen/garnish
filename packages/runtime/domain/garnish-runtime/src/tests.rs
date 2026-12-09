use std::collections::BTreeMap;
use std::process::Command;

use garnish_core::compute::ComputeTarget;
use garnish_core::{ColumnData, Table};
use garnish_pipeline::OpOutput;
use garnish_pipeline::PlotKind;
use garnish_session::{FigureSettings, ViewDoc, builtin_palettes};
use kitchen_contract::ParamValue;
use lienzo::ThemeName;

use crate::node;
use crate::script::Scripts;

fn sepal() -> BTreeMap<String, Table> {
    let t = Table::from_columns(vec![
        ("x", ColumnData::F64(vec![1.0, 5.0, 7.0])),
        ("name", ColumnData::Text(vec!["a,b".into(), "c".into(), "007".into()])),
    ])
    .unwrap();
    BTreeMap::from([("table".to_string(), t)])
}

fn folder(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("garnish-runtime-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join(".garnish/ops")).unwrap();
    dir
}

/// Skipped without `rustc`.
#[test]
fn a_rust_script_runs_over_a_table_with_text() {
    if !Command::new("rustc").arg("--version").output().is_ok_and(|o| o.status.success()) {
        return;
    }
    let dir = folder("rust");
    let code = "// kitchen: name = Keep big\n// kitchen: input table: table\n// kitchen: param limit = 4.0\n// kitchen: output table: table\n\npub fn run(inputs: &Inputs, params: &Params) -> Result<Table, String> {\n    let t = inputs.table(\"table\")?;\n    let x = t.number(\"x\")?;\n    let limit = params.number(\"limit\")?;\n    Ok(t.filter(|i| x[i] > limit))\n}\n";
    std::fs::write(dir.join(".garnish/ops/keep_big.rs"), code).unwrap();
    let out =
        node::run("script:keep_big", &BTreeMap::new(), &sepal(), &mut Scripts::of(&dir), ComputeTarget::Cpu).unwrap();
    let OpOutput::Table(t) = &out[0].1 else { panic!("a table") };
    assert_eq!(t.values("x").unwrap(), [Some(5.0), Some(7.0)]);
    assert_eq!(t.height(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Skipped without Python. A list of rows needs no data-frame library.
#[test]
fn a_marked_python_function_runs_over_a_table() {
    if !Command::new(kitchen_scripts::Tools::detect().python)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        return;
    }
    let dir = folder("python");
    let code = "import garnish\n\n@garnish.op(family=\"Tables\")\ndef rows(table: garnish.Table, extra: float = 2.0) -> garnish.Table:\n    return [{\"n\": len(table) + extra}]\n";
    std::fs::write(dir.join(".garnish/ops/rows.py"), code).unwrap();
    let out = node::run("script:rows", &BTreeMap::new(), &sepal(), &mut Scripts::of(&dir), ComputeTarget::Cpu).unwrap();
    let OpOutput::Table(t) = &out[0].1 else { panic!("a table") };
    assert_eq!(t.values("n").unwrap(), [Some(5.0)]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_figure_node_draws_its_settings() {
    let mut view = ViewDoc::new(1, PlotKind::Histogram);
    view.y = Some("x".into());
    let settings = FigureSettings { view, palette: builtin_palettes().remove(0), theme: ThemeName::Nature };
    let params = BTreeMap::from([("view".to_string(), ParamValue::Text(serde_json::to_string(&settings).unwrap()))]);
    let out =
        node::run("garnish:plot", &params, &sepal(), &mut Scripts::of(std::path::Path::new(".")), ComputeTarget::Cpu)
            .unwrap();
    assert!(matches!(&out[0].1, OpOutput::Figure { svg, .. } if svg.contains("<svg")));
}
