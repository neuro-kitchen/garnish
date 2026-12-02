use super::*;

#[test]
fn screen_titles_match_design_system() {
    let titles: Vec<&str> = Screen::ALL.into_iter().map(Screen::title).collect();
    assert_eq!(titles, vec!["Data", "Statistics", "Figures", "Analyses", "Pipeline", "Code"]);
}

#[test]
fn classic_datasets_load_real_rows() {
    let iris = ExampleKind::Iris.build_table().expect("iris");
    assert_eq!(iris.height(), 150);
    let tooth = ExampleKind::ToothGrowth.build_table().expect("toothgrowth");
    assert_eq!(tooth.height(), 60);
    let sleep = ExampleKind::StudentSleep.build_table().expect("sleep");
    assert_eq!(sleep.height(), 20);
}

#[test]
fn a_chart_view_becomes_a_saved_figure_and_exports() {
    let dir = std::env::temp_dir().join(format!("garnish-vm-figure-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let runtime: Arc<dyn Runtime> = Arc::new(garnish_runtime::local(&dir, ComputeTarget::Cpu, 1).unwrap());
    let mut vm = AppViewModel::new(runtime, dir.clone(), "cpu");
    vm.load_example(ExampleKind::Iris);
    let mut view = session::ViewDoc::new(900, session::PlotKind::Correlogram);
    view.y = Some("sepal_length".into());
    view.groups = Some("species".into());
    vm.session.views.push(view);
    vm.view_figure_for_paper(900).unwrap();
    let fig = vm.figures.last().unwrap().clone();
    assert!(matches!(fig.drawing, garnish_plot::Drawing::Chart(_)));

    // Re-themed with the rest
    vm.set_figure_theme(garnish_plot::ThemeName::Cell);
    let themed = vm.figures.last().unwrap();
    assert_eq!(themed.theme, garnish_plot::ThemeName::Cell);
    assert!(matches!(&themed.drawing, garnish_plot::Drawing::Chart(c) if c.theme == garnish_plot::ThemeName::Cell));

    // The shown figure is the one written, and its spec draws again
    vm.shown_figure = Some(fig.id);
    let svg = dir.join("f.svg");
    vm.export_figure(&svg).unwrap();
    assert_eq!(std::fs::read_to_string(&svg).unwrap(), themed_svg(&vm));
    for ext in ["pdf", "png"] {
        let path = dir.join(format!("f.{ext}"));
        vm.export_figure(&path).unwrap();
        assert!(std::fs::metadata(&path).unwrap().len() > 0);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The last saved figure's SVG, through its spec and the `garnish:plot` op.
fn themed_svg(vm: &AppViewModel) -> String {
    let fig = vm.figures.last().unwrap();
    let params = std::collections::BTreeMap::from([("spec".to_string(), kitchen_contract::ParamValue::Text(fig.drawing.to_json().unwrap()))]);
    match garnish_operations::execute("garnish:plot", &params, &fig.table, ComputeTarget::Cpu).unwrap() {
        garnish_operations::OpOutput::Figure { svg, .. } => svg,
        _ => panic!("garnish:plot makes a figure"),
    }
}
