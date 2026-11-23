//! Older session files, brought to the current version one step at a time.
//!
//! When [`SCHEMA_VERSION`] goes from `n` to `n + 1`:
//! 1. add `fn v{n}_to_v{n+1}(value: &mut Value) -> SessionResult<()>` below, changing the JSON as
//!    the new types expect (rename a field, fill a default, split a value);
//! 2. add it to [`STEPS`] at index `n - 1`;
//! 3. save a file of version `n` as `tests/fixtures/session-v{n}.json`: the test opens every fixture.
//!
//! Steps work on JSON, not on the types: the types of version `n` no longer exist in the code.

use serde_json::Value;

use crate::{Document, SCHEMA_VERSION, SessionError, SessionResult};

/// `STEPS[k]` brings a version `k + 1` document to version `k + 2`.
const STEPS: &[fn(&mut Value) -> SessionResult<()>] = &[];

/// `value` (any version up to the current one) as the current [`Document`].
pub fn to_current(mut value: Value) -> SessionResult<Document> {
    let found = value
        .get("schema_version")
        .and_then(Value::as_u64)
        .ok_or_else(|| SessionError::Invalid("no schema_version".into()))? as u32;
    if found > SCHEMA_VERSION {
        return Err(SessionError::TooNew { found, supported: SCHEMA_VERSION });
    }
    if found == 0 {
        return Err(SessionError::Invalid("schema_version 0".into()));
    }
    for version in found..SCHEMA_VERSION {
        STEPS[(version - 1) as usize](&mut value)?;
        value["schema_version"] = Value::from(version + 1);
    }
    serde_json::from_value(value).map_err(|e| SessionError::Invalid(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_step_per_version() {
        assert_eq!(STEPS.len() as u32, SCHEMA_VERSION - 1, "a migration step for every older version");
    }

    /// Every fixture of an older (or the current) version opens as the current document.
    #[test]
    fn every_fixture_opens() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
        let mut opened = 0;
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.extension().is_some_and(|e| e == "json") {
                let document = crate::open(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
                assert_eq!(document.schema_version, SCHEMA_VERSION);
                opened += 1;
            }
        }
        assert!(opened >= 1, "no fixtures in {dir}");
    }

    #[test]
    fn newer_files_are_refused() {
        let newer = serde_json::json!({ "schema_version": SCHEMA_VERSION + 1, "name": "x" });
        assert!(matches!(to_current(newer), Err(SessionError::TooNew { .. })));
    }

    /// The committed JSON Schema is the one these types generate.
    #[test]
    fn committed_schema_is_current() {
        let schema = serde_json::to_string_pretty(&schemars::schema_for!(Document)).unwrap() + "\n";
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/public/schemas/session.schema.json");
        if std::env::var_os("UPDATE_SCHEMAS").is_some() {
            std::fs::write(path, &schema).unwrap();
        }
        let committed = std::fs::read_to_string(path).unwrap_or_default();
        assert!(committed == schema, "{path} is stale: run the tests with UPDATE_SCHEMAS=1 and commit it");
    }
}
