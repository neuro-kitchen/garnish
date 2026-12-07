use super::*;

/// Runs every queued call to the runtime, as the views do off the UI thread, until none is left.
fn settle(vm: &mut AppViewModel) {
    while vm.has_calls() {
        for c in vm.take_calls() {
            let (then, answer) = c.run();
            vm.finish_call(then, answer);
        }
    }
}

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
    settle(&mut vm);
    let mut view = session::ViewDoc::new(900, session::PlotKind::Correlogram);
    view.y = Some("sepal_length".into());
    view.groups = Some("species".into());
    vm.session.views.push(view);
    vm.view_figure_for_paper(900).unwrap();
    settle(&mut vm);
    let fig = vm.figures.last().unwrap().clone();
    assert!(matches!(fig.drawing, garnish_plot::Drawing::Chart(_)));

    // Re-themed with the rest
    vm.set_figure_theme(garnish_plot::ThemeName::Cell);
    settle(&mut vm);
    let themed = vm.figures.last().unwrap();
    assert_eq!(themed.theme, garnish_plot::ThemeName::Cell);
    assert!(matches!(&themed.drawing, garnish_plot::Drawing::Chart(c) if c.theme == garnish_plot::ThemeName::Cell));

    // The shown figure is the one written, and its spec draws again
    vm.shown_figure = Some(fig.id);
    let svg = dir.join("f.svg");
    vm.export_figure(&svg).unwrap();
    settle(&mut vm);
    assert_eq!(std::fs::read_to_string(&svg).unwrap(), themed_svg(&vm));
    for ext in ["pdf", "png"] {
        let path = dir.join(format!("f.{ext}"));
        vm.export_figure(&path).unwrap();
        settle(&mut vm);
        assert!(std::fs::metadata(&path).unwrap().len() > 0);
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The last saved figure's SVG, drawn again by the runtime from its table and spec.
fn themed_svg(vm: &AppViewModel) -> String {
    let fig = vm.figures.last().unwrap();
    let body = serde_json::json!({ "table": fig.table, "drawing": fig.drawing });
    let out = crate::calls::app_call(vm.runtime.as_ref(), &vm.caller, "garnish.figure.svg", body).unwrap();
    out["svg"].as_str().unwrap().to_string()
}

#[test]
fn a_session_reopens_with_its_steps_and_figures() {
    let dir = std::env::temp_dir().join(format!("garnish-vm-session-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let runtime: Arc<dyn Runtime> = Arc::new(garnish_runtime::local(&dir, ComputeTarget::Cpu, 1).unwrap());
    let mut vm = AppViewModel::new(runtime.clone(), dir.clone(), "cpu");
    // A table in the session's folder is named relative to it
    garnish_io::write_table(&ExampleKind::Iris.build_table().unwrap(), &dir.join("iris.csv")).unwrap();
    vm.open_path(dir.join("iris.csv"));
    settle(&mut vm);
    vm.add_curation_step(CurationOpKind::Filter {
        column: "species".into(),
        cmp: FilterCmp::Ne,
        value: "setosa".into(),
    });
    settle(&mut vm);
    let view = vm.session.views[0].id;
    vm.view_figure_for_paper(view).unwrap();
    settle(&mut vm);
    let before = vm.session_doc();
    let path = dir.join("session.json");
    vm.save_session(&path).unwrap();
    assert_eq!(session::SessionDoc::load(&path).unwrap().source.as_deref(), Some("iris.csv"));

    let mut other = AppViewModel::new(runtime, dir.clone(), "cpu");
    let opened = other.session_job(path).run();
    other.take_session(opened);
    settle(&mut other);
    assert_eq!(other.error, None);
    assert_eq!(other.session_doc(), before);
    assert_eq!(other.active_table.as_ref().unwrap().rows(), 100);
    assert_eq!(other.raw_table.as_ref().unwrap().rows(), 150);
    assert!(!other.figures.last().unwrap().table.is_empty());
    // A file that is not a session changes nothing
    let bad = other.session_job(dir.join("iris.csv")).run();
    other.take_session(bad);
    settle(&mut other);
    assert!(other.error.is_some());
    assert_eq!(other.session_doc(), before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn saving_never_touches_raw() {
    let dir = std::env::temp_dir().join(format!("garnish-vm-raw-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let runtime: Arc<dyn Runtime> = Arc::new(garnish_runtime::local(&dir, ComputeTarget::Cpu, 1).unwrap());
    let mut vm = AppViewModel::new(runtime, dir.clone(), "cpu");
    let raw = dir.join("iris.csv");
    garnish_io::write_table(&ExampleKind::Iris.build_table().unwrap(), &raw).unwrap();
    let bytes = std::fs::read(&raw).unwrap();
    vm.open_path(raw.clone());
    settle(&mut vm);
    vm.add_curation_step(CurationOpKind::Filter {
        column: "species".into(),
        cmp: FilterCmp::Eq,
        value: "setosa".into(),
    });
    settle(&mut vm);
    assert!(vm.save_table(&raw).is_err());
    assert!(vm.save_session(&raw).is_err());
    assert!(vm.export_figure(&raw).is_err());
    let new = dir.join("setosa.csv");
    vm.save_table(&new).unwrap();
    settle(&mut vm);
    assert_eq!(vm.error, None);
    assert_eq!(garnish_io::read_table(&new).unwrap().height(), 50);
    // A new file each time: the runtime refuses the same name
    vm.save_table(&new).unwrap();
    settle(&mut vm);
    assert!(vm.error.is_some(), "a new file each time");
    assert_eq!(std::fs::read(&raw).unwrap(), bytes);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A table opened, its columns used by code, changed outside: the files stay, and the change is told.
#[test]
fn variables_are_kept_and_a_changed_raw_file_is_told() {
    use kitchen_scripts::{Sent, Variables as _};
    let dir = std::env::temp_dir().join(format!("garnish-vm-variables-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let runtime: Arc<dyn Runtime> = Arc::new(garnish_runtime::local(&dir, ComputeTarget::Cpu, 1).unwrap());
    let mut vm = AppViewModel::new(runtime.clone(), dir.clone(), "cpu");
    let raw = dir.join("iris.csv");
    garnish_io::write_table(&ExampleKind::Iris.build_table().unwrap(), &raw).unwrap();
    vm.open_path(raw.clone());
    settle(&mut vm);
    let number = vm.console_tables().column("iris", "sepal_length").unwrap();
    assert_eq!(number.values.1, 150 * 8);
    assert!(number.file.starts_with(dir.canonicalize().unwrap().join(".garnish/variables")));
    let list = std::fs::read_to_string(dir.join(".garnish/workspace.json")).unwrap();
    assert!(list.contains("\"iris\"") && list.contains("0.arrow"), "{list}");

    // Steps give other data under the same name; raw is beside it
    let before = vm.console_tables().list()[0].version.clone();
    vm.add_curation_step(CurationOpKind::Filter {
        column: "species".into(),
        cmp: FilterCmp::Eq,
        value: "setosa".into(),
    });
    settle(&mut vm);
    let vars = vm.console_tables().list();
    assert_eq!((vars[0].rows, vars[1].name.as_str(), vars[1].rows), (50, "iris_raw", 150));
    assert_ne!(vars[0].version, before);
    assert_eq!(vars[1].version, before);

    // A table code handed over is there again in another run, which uses the same column files
    let sent = dir.join("sent.csv");
    std::fs::write(&sent, "a\n1\n").unwrap();
    vm.take_sent(vec![Sent { name: "my table".into(), file: sent.clone() }]);
    settle(&mut vm);
    assert!(!sent.exists());
    let mut other = AppViewModel::new(runtime, dir.clone(), "cpu");
    other.restore_variables();
    settle(&mut other);
    assert_eq!(other.console_tables().list()[0].name, "my_table");
    other.open_path(raw.clone());
    settle(&mut other);
    assert_eq!(other.console_tables().column("iris", "sepal_length").unwrap(), number);

    let mut check = || {
        let c = other.raw_check().unwrap();
        let now = c.run();
        other.take_raw_check(c, now).then(|| other.error.clone().unwrap())
    };
    assert_eq!(check(), None);
    std::fs::write(&raw, "x\n1\n").unwrap();
    assert!(check().unwrap().contains("changed outside"));
    assert_eq!(check(), None, "told once");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A table is a handle: the runtime holds it, the screen asks for rows and gets its columns.
#[test]
fn a_table_is_a_handle_and_rows_are_asked_for() {
    let dir = std::env::temp_dir().join(format!("garnish-vm-handle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let runtime: Arc<dyn Runtime> = Arc::new(garnish_runtime::local(&dir, ComputeTarget::Cpu, 1).unwrap());
    let mut vm = AppViewModel::new(runtime.clone(), dir.clone(), "cpu");
    vm.load_example(ExampleKind::Iris);
    settle(&mut vm);
    let t = vm.active_table.clone().unwrap();
    assert_eq!((t.rows(), t.levels("species")), (150, 3));
    assert!(vm.active_scene.is_some(), "the quick plot drawn by the runtime");
    let rows = match runtime
        .call(
            &vm.caller,
            kitchen_client::Request::TableRange {
                table: t.handle.clone(),
                columns: vec![],
                start: 145,
                len: 10,
                view: serde_json::Value::Null,
                compression: String::new(),
            },
        )
        .unwrap()
    {
        kitchen_client::Answer::Rows { rows } => rows,
        other => panic!("{other:?}"),
    };
    assert_eq!(garnish_core::Table::from_ipc(&rows.ipc).unwrap().height(), 5);
    // A role changed is kept by the runtime
    let before = t.column("species").unwrap().role;
    vm.cycle_column_role("species");
    settle(&mut vm);
    assert_ne!(vm.active_table.as_ref().unwrap().column("species").unwrap().role, before);
    let _ = std::fs::remove_dir_all(&dir);
}
