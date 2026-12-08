//! Older sessions brought to [`SESSION_VERSION`], one step per version, on the JSON before it is
//! read: a step can rename, move or drop what the types no longer have.
//!
//! | From | To | What changed |
//! |---|---|---|
//! | 1 (no `schema_version`) | 2 | `size_by` dropped (nothing drew it); plot kinds as in `garnish-pipeline`'s catalog (`strip` reads as `beeswarm`) |
//! | 2 | 3 | curation steps and saved figures added (none) |

use serde_json::Value;

use crate::{SESSION_VERSION, SessionDoc};

/// `value` read as a session of this version, through every step from its own.
pub fn migrate(mut value: Value) -> Result<SessionDoc, String> {
    let mut version = value.get("schema_version").and_then(Value::as_u64).unwrap_or(1) as u32;
    if version > SESSION_VERSION {
        return Err(format!("session version {version} is newer than this garnish reads ({SESSION_VERSION})"));
    }
    while version < SESSION_VERSION {
        match version {
            1 => v1_to_v2(&mut value),
            _ => {}
        }
        version += 1;
    }
    if let Some(o) = value.as_object_mut() {
        o.insert("schema_version".into(), Value::from(SESSION_VERSION));
    }
    serde_json::from_value(value).map_err(|e| format!("session.json: {e}"))
}

/// Version 1 to 2: views lose `size_by`.
fn v1_to_v2(value: &mut Value) {
    if let Some(views) = value.get_mut("views").and_then(Value::as_array_mut) {
        for v in views {
            if let Some(o) = v.as_object_mut() {
                o.remove("size_by");
            }
        }
    }
}
