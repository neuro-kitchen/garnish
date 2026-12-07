//! The engine's answers to the page's calls, over any [`Service`]: the same calls `garnish serve`
//! answers (kitchen's runtime API), for the tables among the files the page picked. Plain Rust,
//! tested natively.

use garnish_service::Service;
use kitchen_client::{Answer, Request, RuntimeError, SourceEntry, TableRows};

/// The file names the engine opens as tables (by extension).
pub const TABLES: &[&str] = &["csv", "tsv", "txt", "parquet", "arrow", "ipc", "feather", "json", "ndjson", "jsonl"];

/// Whether `path` names a table the engine opens.
pub fn is_table(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ext)| TABLES.contains(&ext.to_ascii_lowercase().as_str()))
}

/// Answers `request` with `service`; `files`: the picked files' paths (for `sources`).
pub fn answer(service: &Service, files: &[String], request: Request) -> Result<Answer, RuntimeError> {
    let fail = RuntimeError::Invalid;
    Ok(match request {
        Request::Hello { .. } => Answer::Welcome {
            contract: kitchen_contract::CONTRACT_VERSION.into(),
            capabilities: vec!["tables".into(), "app".into()],
            apps: vec!["garnish".into()],
        },
        Request::Types => Answer::Types { types: kitchen_contract::types::shared() },
        // Ops run on a server or the desktop app (Python, the GPU); a page draws and checks
        Request::Ops { .. } => Answer::Ops { ops: Vec::new() },
        Request::Sources => Answer::Sources {
            sources: files
                .iter()
                .filter(|p| is_table(p))
                .map(|path| SourceEntry {
                    path: path.clone(),
                    ty: kitchen_contract::Type::new("table"),
                    format: kitchen_contract::Format::parse(path.rsplit_once('.').map(|(_, e)| e).unwrap_or("csv"))
                        .unwrap_or_else(|_| kitchen_contract::Format::parse("csv").expect("a format")),
                })
                .collect(),
        },
        Request::TableOpen { path, steps } => {
            Answer::Table { info: service.open(&path, &steps).map_err(RuntimeError::NotFound)? }
        }
        Request::TableRange { table, columns, start, len, view, compression } => {
            let (total, ipc) = service.rows(&table, &columns, start, len, &view).map_err(fail)?;
            Answer::Rows { rows: TableRows { start, total, ipc, compression } }
        }
        Request::TableClose { table } => {
            service.close(&table);
            Answer::Done
        }
        Request::AppCall { method, body } => Answer::AppAnswer { body: service.call(&method, &body).map_err(fail)? },
        _ => {
            return Err(RuntimeError::Unsupported(
                "a page alone does not answer this: it needs `garnish serve` or the desktop app".into(),
            ));
        }
    })
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::sync::{Arc, Mutex};

    use garnish_core::compute::ComputeTarget;
    use garnish_core::{ColumnData, Table};
    use garnish_service::Files;
    use serde_json::{Value, json};

    use super::*;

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
            if Some(path) == raw {
                return Err("raw".into());
            }
            self.write(table, path).map(|_| ())
        }
    }

    #[test]
    fn a_page_opens_ranges_and_draws() {
        let files = Arc::new(Memory::default());
        let t = Table::from_columns(vec![("x", ColumnData::F64((0..50).map(f64::from).collect()))]).unwrap();
        files.write(&t, "picked/x.csv").unwrap();
        let service = Service::new(files, ComputeTarget::Cpu);
        let listed = vec!["picked/x.csv".to_string(), "picked/notes.md".to_string()];
        match answer(&service, &listed, Request::Sources).unwrap() {
            Answer::Sources { sources } => assert_eq!(sources.len(), 1),
            other => panic!("{other:?}"),
        }
        let info =
            match answer(&service, &listed, Request::TableOpen { path: "picked/x.csv".into(), steps: Value::Null })
                .unwrap()
            {
                Answer::Table { info } => info,
                other => panic!("{other:?}"),
            };
        let range = Request::TableRange {
            table: info.id.clone(),
            columns: vec![],
            start: 40,
            len: 20,
            view: Value::Null,
            compression: String::new(),
        };
        match answer(&service, &listed, range).unwrap() {
            Answer::Rows { rows } => {
                assert_eq!(rows.total, 50);
                assert_eq!(Table::from_ipc(&rows.ipc).unwrap().height(), 10);
            }
            other => panic!("{other:?}"),
        }
        let samples = Request::AppCall {
            method: "garnish.column.samples".into(),
            body: json!({ "table": info.id, "column": "x" }),
        };
        assert!(matches!(answer(&service, &listed, samples).unwrap(), Answer::AppAnswer { .. }));
        assert!(answer(&service, &listed, Request::TableClose { table: info.id }).is_ok());
    }
}
