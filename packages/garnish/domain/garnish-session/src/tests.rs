use std::collections::BTreeMap;

use kitchen_contract::ParamValue;

use super::*;

fn scatter_with_steps() -> ViewDoc {
    let mut v = ViewDoc::new(1, PlotKind::Scatter);
    v.x = Some("PC1".into());
    v.y = Some("PC2".into());
    v.groups = Some("cluster".into());
    v.color_by = Some("cluster".into());
    v.columns = vec!["sepal_length".into(), "sepal_width".into()];
    v.transforms = vec!["garnish:pca".into(), "garnish:kmeans".into()];
    v.test_id = "garnish:describe".into();
    v.draw_overlay = true;
    v
}

#[test]
fn session_compiles_valid_pipeline() {
    let mut doc =
        SessionDoc { source: Some("iris.parquet".into()), views: vec![scatter_with_steps()], ..Default::default() };
    doc.analyses.push(AnalysisDoc {
        id: 1,
        op: "garnish:welch_anova".into(),
        inputs: BTreeMap::from([("value".into(), "sepal_length".into()), ("by".into(), "species".into())]),
        options: BTreeMap::new(),
        provider: "garnish".into(),
    });
    let p = doc.compile_pipeline();
    // The analysis, and the plot's two column steps (PCA, then k-means on its scores)
    assert_eq!(p.nodes.len(), 3, "{:?}", p.nodes.keys().collect::<Vec<_>>());
    assert!(p.nodes.contains_key("a1"));
    assert!(p.nodes.contains_key("v1_step1") && p.nodes.contains_key("v1_step2"));
    assert_eq!(p.nodes["a1"].params.get("by"), Some(&ParamValue::Text("species".into())));
    assert!(doc.analyses[0].ready());
}

#[test]
fn a_version_1_session_reads() {
    // Written before the version was kept: `size_by`, `strip`, the bracket style as before
    let v1 = r#"{
        "source": "iris.csv", "palette": "Okabe-Ito",
        "views": [{
            "id": 3, "kind": "strip", "x": null, "y": "sepal_length", "groups": "species",
            "color_by": null, "size_by": "petal_width", "pair_by": null, "columns": [],
            "show_points": true, "show_ci": false, "transforms": [], "test_id": "",
            "provider": "garnish", "draw_overlay": true, "bracket_style": "exact_p"
        }]
    }"#;
    let doc = SessionDoc::from_json(v1).unwrap();
    assert_eq!(doc.schema_version, SESSION_VERSION);
    assert_eq!(doc.views[0].kind, PlotKind::Beeswarm);
    assert_eq!(doc.views[0].bracket_style, BracketLabel::ExactP);
    assert_eq!(doc.views[0].bins, 24);
    // And it round-trips at this version
    assert_eq!(SessionDoc::from_json(&doc.to_json()).unwrap(), doc);
}

#[test]
fn a_newer_session_is_refused() {
    let err =
        SessionDoc::from_json(r#"{"schema_version": 99, "source": null, "palette": "x", "views": []}"#).unwrap_err();
    assert!(err.contains("newer"), "{err}");
}

#[test]
fn views_map_inputs_by_role() {
    let mut v = ViewDoc::new(1, PlotKind::Sankey);
    for role in v.kind.inputs() {
        v.set_input(role.param, Some(format!("col_{}", role.param)));
    }
    assert_eq!(v.x.as_deref(), Some("col_x"));
    assert_eq!(v.groups.as_deref(), Some("col_group"));
    assert_eq!(v.input("y").as_deref(), Some("col_y"));
    v.set_input("columns", Some("a, b,".into()));
    assert_eq!(v.columns, ["a", "b"]);
}

#[test]
fn views_draw_as_figures_or_charts() {
    let mut v = ViewDoc::new(1, PlotKind::Box);
    assert!(v.chart(false, &[]).is_none());
    v.kind = PlotKind::Scatter;
    assert!(v.chart(false, &[]).is_none());
    v.z = Some("z".into());
    assert_eq!(v.chart(false, &[]).unwrap().kind, garnish_plot::ChartKind::Scatter3d);
    v.kind = PlotKind::Sankey;
    assert_eq!(v.chart(true, &[]).unwrap().theme, garnish_plot::ThemeName::Dark);
}

#[test]
fn report_reproduces_with_the_same_op() {
    let r = build_paper_report("rates.csv", "garnish:welch_anova", "F = 3.1", "rate", Some("condition"));
    assert_eq!(r.cli_command, "garnish run welch_anova \"rates.csv\" value=rate by=condition");
    assert!(
        r.python_code.contains("garnish.run(\"garnish:welch_anova\", \"rates.csv\", value=\"rate\", by=\"condition\")")
    );
}

/// The committed JSON Schemas (`docs/public/schemas/`) are the types'; `GARNISH_BLESS=1` rewrites
/// them. The pipeline's schema is kitchen-contract's.
#[test]
fn json_schemas_are_current() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../docs/public/schemas");
    let schemas = [
        ("session.schema.json", schemars::schema_for!(SessionDoc)),
        ("figure.schema.json", schemars::schema_for!(garnish_plot::Figure)),
        ("chart.schema.json", schemars::schema_for!(garnish_plot::Chart)),
        ("pipeline.schema.json", schemars::schema_for!(kitchen_contract::Pipeline)),
    ];
    let bless = std::env::var_os("GARNISH_BLESS").is_some();
    let mut stale = Vec::new();
    for (name, schema) in schemas {
        let text = serde_json::to_string_pretty(&schema).unwrap() + "\n";
        let path = dir.join(name);
        if bless {
            std::fs::write(&path, &text).unwrap();
        } else if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            stale.push(name);
        }
    }
    assert!(
        stale.is_empty(),
        "stale JSON Schemas {stale:?}: run the test with GARNISH_BLESS=1 and commit docs/public/schemas"
    );
}

#[test]
fn curation_and_figures_are_kept_and_compiled() {
    use garnish_core::{ColumnData, CurationOpKind, CurationStep, Table};
    let view = scatter_with_steps();
    let drawing = Drawing::Chart(garnish_plot::Chart::new(garnish_plot::ChartKind::Sankey));
    let kind = CurationOpKind::DropNulls { column: None };
    let doc = SessionDoc {
        curation: vec![CurationStep { id: 1, enabled: true, kind }],
        figures: vec![FigureDoc { id: 4, title: "Flow".into(), subtitle: String::new(), view: Some(view), drawing }],
        ..Default::default()
    };
    let back = SessionDoc::from_json(&doc.to_json()).unwrap();
    assert_eq!(back, doc);
    let g = doc.compile_pipeline();
    assert_eq!(g.nodes.keys().collect::<Vec<_>>(), ["curate", "f4"]);
    assert!(matches!(g.nodes["f4"].params.get("steps"), Some(ParamValue::Text(s)) if s.contains("garnish:pca")));
    // The curate node gives what the session's own curation gives
    let t = Table::from_columns(vec![("x", ColumnData::F64(vec![1.0, f64::NAN]))]).unwrap();
    let out = garnish_operations::execute(
        "garnish:curate",
        &g.nodes["curate"].params,
        &t,
        garnish_core::compute::ComputeTarget::Cpu,
    );
    assert!(matches!(out, Ok(garnish_operations::OpOutput::Table(t)) if t.height() == 1));
    assert_eq!(doc.curated(&t).unwrap().height(), 1);
}
