use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use garnish_core::compute::ComputeTarget;
use garnish_core::{ColumnData, CurationOpKind, CurationStep, Table};
use garnish_session::{PlotKind, ViewDoc};
use serde_json::json;

use super::*;

/// Files in memory: what a page's worker has.
#[derive(Default)]
struct Memory(Mutex<HashMap<String, Table>>);

impl Files for Memory {
    fn read(&self, path: &str) -> Result<Table, String> {
        self.0.lock().unwrap().get(path).cloned().ok_or_else(|| format!("no file {path}"))
    }
    fn write(&self, table: &Table, path: &str) -> Result<String, String> {
        self.0.lock().unwrap().insert(path.into(), table.clone());
        Ok(path.into())
    }
    fn save(&self, table: &Table, path: &str, raw: Option<&str>) -> Result<(), String> {
        if Some(path) == raw || self.0.lock().unwrap().contains_key(path) {
            return Err(format!("{path} is there: choose another name"));
        }
        self.write(table, path).map(|_| ())
    }
}

fn rates() -> Table {
    Table::from_columns(vec![
        ("rate", ColumnData::F64((0..1000).map(|i| (i % 97) as f64).collect())),
        ("group", ColumnData::Text((0..1000).map(|i| ["a", "b", "c"][i % 3].to_string()).collect())),
    ])
    .unwrap()
}

fn service() -> (Arc<Memory>, Service) {
    let files = Arc::new(Memory::default());
    files.write(&rates(), "rates.parquet").unwrap();
    (files.clone(), Service::new(files, ComputeTarget::Cpu))
}

#[test]
fn a_table_is_opened_once_and_read_by_rows() {
    let (_, s) = service();
    let info = s.open("rates.parquet", &serde_json::Value::Null).unwrap();
    assert_eq!((info.rows, info.columns.len()), (1000, 2));
    assert_eq!(s.open("rates.parquet", &serde_json::Value::Null).unwrap().id, info.id, "the same id");
    assert_eq!(Extra::of(&info).levels["group"], 3);

    // The rows asked for, with their numbers
    let (total, ipc) = s.rows(&info.id, &[], 10, 5, &serde_json::Value::Null).unwrap();
    let t = Table::from_ipc(&ipc).unwrap();
    assert_eq!((total, t.height()), (1000, 5));
    assert_eq!(t.values(ROW).unwrap()[0], Some(10.0));

    // Sorted, descending, only group b, one column
    let view = json!({ "sort": { "column": "rate", "descending": true }, "only": { "column": "group", "value": "b" } });
    let (total, ipc) = s.rows(&info.id, &["rate".into()], 0, 3, &view).unwrap();
    let t = Table::from_ipc(&ipc).unwrap();
    assert_eq!(total, 333);
    assert_eq!(t.names(), ["rate", ROW]);
    assert_eq!(t.values("rate").unwrap()[0], Some(96.0));
    // Past the end: none
    assert_eq!(
        Table::from_ipc(&s.rows(&info.id, &[], 2000, 5, &serde_json::Value::Null).unwrap().1).unwrap().height(),
        0
    );
}

#[test]
fn curation_steps_make_another_table_and_raw_stays() {
    let (files, s) = service();
    let steps = vec![CurationStep { id: 1, enabled: true, kind: CurationOpKind::DropNulls { column: None } }];
    let raw = s.open("rates.parquet", &serde_json::Value::Null).unwrap();
    let curated = s.open("rates.parquet", &serde_json::to_value(&steps).unwrap()).unwrap();
    assert_ne!(raw.id, curated.id);
    assert_eq!(Extra::of(&curated).reports.len(), 1);
    // A save never writes over raw
    let body = json!({ "table": curated.id, "path": "rates.parquet", "raw": "rates.parquet" });
    assert!(s.call("garnish.table.save", &body).is_err());
    s.call("garnish.table.save", &json!({ "table": curated.id, "path": "kept.parquet", "raw": "rates.parquet" }))
        .unwrap();
    assert_eq!(files.read("rates.parquet").unwrap().height(), 1000);
    // A role changed is the table's description again
    let info: kitchen_client::TableInfo = serde_json::from_value(
        s.call("garnish.table.role", &json!({ "table": raw.id, "column": "group", "role": "group" })).unwrap(),
    )
    .unwrap();
    assert_eq!(info.columns[1].role, "group");
}

#[test]
fn a_view_is_drawn_as_it_was_in_the_app() {
    let (_, s) = service();
    let info = s.open("rates.parquet", &serde_json::Value::Null).unwrap();
    let mut view = ViewDoc::new(1, PlotKind::Box);
    view.y = Some("rate".into());
    view.groups = Some("group".into());
    let ask = DrawRequest { table: info.id.clone(), view: view.clone(), dark: false, palette: vec![], theme: None };
    let drawn = s.draw(&ask);
    assert!(drawn.scene.is_some(), "{:?}", drawn.error);
    assert!(!drawn.checks.is_empty());
    assert!(drawn.tests.iter().any(|t| t.2), "a test fits");
    // The same over the wire's JSON
    let back: Drawn =
        serde_json::from_value(s.call("garnish.view.draw", &serde_json::to_value(&ask).unwrap()).unwrap()).unwrap();
    assert_eq!(back.scene, drawn.scene);
    // The view's table is kept open; a figure of it draws and writes SVG
    let vt: kitchen_client::TableInfo =
        serde_json::from_value(s.call("garnish.view.table", &json!({ "table": info.id, "view": view })).unwrap())
            .unwrap();
    let drawing = view.drawing(&s.table(&vt.id).unwrap(), false, &[]).unwrap();
    let svg = s.call("garnish.figure.svg", &json!({ "table": vt.id, "drawing": drawing })).unwrap();
    assert!(svg["svg"].as_str().unwrap().contains("<svg"));
}

#[test]
fn examples_open_by_name() {
    let (_, s) = service();
    let info = s.open("example:iris", &serde_json::Value::Null).unwrap();
    assert_eq!((info.name.as_str(), info.rows), ("iris", 150));
    assert!(s.open("example:nothing", &serde_json::Value::Null).is_err());
    let samples = s.call("garnish.column.samples", &json!({ "table": info.id, "column": "species" })).unwrap();
    assert_eq!(samples.as_array().unwrap().len(), 3);
}

/// A server's files stay in its folder; the desktop's may be anywhere its user chose.
#[cfg(not(target_family = "wasm"))]
#[test]
fn a_server_refuses_paths_outside_its_folder() {
    let base = std::env::temp_dir().join(format!("garnish-service-disk-{}", std::process::id()));
    let folder = base.join("served");
    std::fs::create_dir_all(&folder).unwrap();
    let outside = base.join("outside.csv").display().to_string();
    let server = Disk::new(&folder);
    assert!(server.write(&rates(), &outside).is_err());
    assert!(server.save(&rates(), &outside, None).is_err());
    assert!(server.write_figure("<svg/>", &base.join("f.svg").display().to_string(), None).is_err());
    assert!(server.write(&rates(), "../outside.csv").is_err());
    assert!(!std::path::Path::new(&outside).exists());
    // A table made for a run is made again; any other file that is there stays as it is
    server.write(&rates(), ".garnish/tables/t.parquet").unwrap();
    server.write(&rates(), ".garnish/tables/t.parquet").unwrap();
    server.write(&rates(), "in.csv").unwrap();
    assert!(server.write(&rates(), "in.csv").is_err());
    assert!(server.write(&rates(), ".garnish/ops/x.csv").is_err());
    assert!(server.locate(".garnish/authority/ca.key.pem").is_err());
    assert!(server.locate("in.csv").unwrap().ends_with("in.csv"));
    assert!(Disk::anywhere(&folder).write(&rates(), &outside).is_ok());
    let _ = std::fs::remove_dir_all(&base);
}
