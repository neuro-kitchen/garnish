//! The garnish session document: the one thing the app, the command line and an agent (MCP) all
//! read and change. Everything a user does that should survive (and undo) is a [`Command`] applied
//! to a [`Session`]; a front end never edits the document's fields itself.
//!
//! The file is JSON, versioned ([`SCHEMA_VERSION`]); [`open`] migrates any older version
//! ([`migrate`]), and `docs/public/schemas/session.schema.json` is generated from these types and
//! checked by a test, so a format change is visible in review.

mod command;
mod document;
mod error;
pub mod migrate;

pub use command::{Command, Session};
pub use document::{Document, SCHEMA_VERSION, ViewDoc};
pub use error::{SessionError, SessionResult};

use std::path::Path;

/// Reads a session file, migrated to the current version.
pub fn open(path: &Path) -> SessionResult<Document> {
    let text = std::fs::read_to_string(path).map_err(|e| SessionError::File(format!("{}: {e}", path.display())))?;
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| SessionError::Invalid(e.to_string()))?;
    migrate::to_current(value)
}

/// Writes `document` (always the current version).
pub fn save(document: &Document, path: &Path) -> SessionResult<()> {
    let text = serde_json::to_string_pretty(document).map_err(|e| SessionError::Invalid(e.to_string()))?;
    std::fs::write(path, text + "\n").map_err(|e| SessionError::File(format!("{}: {e}", path.display())))
}
