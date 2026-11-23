//! The requests a client sends and the answers it gets. Change them only with [`PROTOCOL_VERSION`]:
//! a client and a server of different versions refuse each other at `Hello`, plainly.

use garnish_session::{Command, Document};
use garnish_view::Pyramid;
use serde::{Deserialize, Serialize};

pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "request", rename_all = "snake_case")]
pub enum Request {
    Hello {
        version: u32,
    },
    Document,
    Apply {
        command: Command,
    },
    Undo,
    Redo,
    /// The pyramid of row `row` of source `source`, with `base` values per finest bin.
    Envelope {
        source: usize,
        row: usize,
        base: usize,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "answer", rename_all = "snake_case")]
pub enum Answer {
    Hello { version: u32 },
    Document { document: Document },
    Pyramid { pyramid: Pyramid },
    Error { message: String },
}
