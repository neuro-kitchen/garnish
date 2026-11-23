//! garnish for agents: the tools of the Model Context Protocol (MCP). An agent works as a person
//! does in the app: it reads the session document and changes it through the same
//! [`Command`]s, which are recorded and undoable, and it saves the session the app opens.
//!
//! `garnish mcp` serves these over stdio ([`serve_stdio`]); the app will host the same tools, so an
//! agent in its chat works on what the window shows.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use garnish_session::{Command, Document, Session};
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::schemars::{self, JsonSchema};
use rmcp::{ServerHandler, tool, tool_handler, tool_router};
use serde::Deserialize;
use serde_json::Value;

struct State {
    session: Session,
    /// The session's file, once saved or loaded.
    file: Option<PathBuf>,
}

#[derive(Clone)]
pub struct Tools {
    state: Arc<Mutex<State>>,
}

impl Default for Tools {
    fn default() -> Self {
        Self { state: Arc::new(Mutex::new(State { session: Session::new(Document::new("untitled")), file: None })) }
    }
}

impl Tools {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn document_json(&self) -> CallToolResult {
        match serde_json::to_string_pretty(self.state().session.document()) {
            Ok(text) => ok(text),
            Err(e) => fail(e.to_string()),
        }
    }
}

fn ok(v: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(v.into())])
}

fn fail(e: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(e.into())])
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct CommandArg {
    /// A command as JSON, e.g. {"command": "rename", "name": "run 3"}; see command_reference.
    pub command: Value,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct PathArg {
    /// A file path (a session .json).
    pub path: String,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SpecArg {
    /// A pipeline spec as JSON: {"schema_version": 1, "nodes": [{"id", "op", "inputs", "params"}]}.
    pub spec: Value,
}

#[tool_router]
impl Tools {
    #[tool(
        description = "The session document: its sources, pipeline and views (JSON).",
        annotations(read_only_hint = true)
    )]
    async fn get_document(&self) -> CallToolResult {
        self.document_json()
    }

    #[tool(
        description = "The JSON Schema of the commands apply_command takes: every kind of change.",
        annotations(read_only_hint = true)
    )]
    async fn command_reference(&self) -> CallToolResult {
        match serde_json::to_string_pretty(&schemars::schema_for!(Command)) {
            Ok(text) => ok(text),
            Err(e) => fail(e.to_string()),
        }
    }

    #[tool(description = "Applies one change to the session (recorded, undoable) and returns the document after it.")]
    async fn apply_command(&self, Parameters(a): Parameters<CommandArg>) -> CallToolResult {
        let command: Command = match serde_json::from_value(a.command) {
            Ok(c) => c,
            Err(e) => return fail(format!("not a command ({e}); see command_reference")),
        };
        if let Err(e) = self.state().session.apply(command) {
            return fail(e.to_string());
        }
        self.document_json()
    }

    #[tool(description = "Undoes the last change and returns the document after it.")]
    async fn undo(&self) -> CallToolResult {
        if let Err(e) = self.state().session.undo() {
            return fail(e.to_string());
        }
        self.document_json()
    }

    #[tool(
        description = "Checks a pipeline spec without running it: the order its nodes run in, or why it cannot run.",
        annotations(read_only_hint = true)
    )]
    async fn check_pipeline(&self, Parameters(a): Parameters<SpecArg>) -> CallToolResult {
        let spec: garnish_pipeline::PipelineSpec = match serde_json::from_value(a.spec) {
            Ok(s) => s,
            Err(e) => return fail(format!("not a pipeline spec: {e}")),
        };
        match spec.order() {
            Ok(order) => ok(order.iter().map(|n| n.id.as_str()).collect::<Vec<_>>().join(" → ")),
            Err(e) => fail(e.to_string()),
        }
    }

    #[tool(description = "The file formats sources can be read from.", annotations(read_only_hint = true))]
    async fn list_formats(&self) -> CallToolResult {
        ok(garnish_io::Formats::builtin().names().join(", "))
    }

    #[tool(description = "Writes the session to a .json file (the app and `garnish session` read it).")]
    async fn save_session(&self, Parameters(a): Parameters<PathArg>) -> CallToolResult {
        let path = PathBuf::from(&a.path);
        let mut state = self.state();
        match garnish_session::save(state.session.document(), &path) {
            Ok(()) => {
                state.file = Some(path);
                ok(format!("saved {}", a.path))
            }
            Err(e) => fail(e.to_string()),
        }
    }

    #[tool(
        description = "Reads a session .json (from the app, or saved earlier) to continue from; older versions are migrated."
    )]
    async fn load_session(&self, Parameters(a): Parameters<PathArg>) -> CallToolResult {
        let path = PathBuf::from(&a.path);
        match garnish_session::open(&path) {
            Ok(document) => {
                *self.state() = State { session: Session::new(document), file: Some(path) };
                self.document_json()
            }
            Err(e) => fail(e.to_string()),
        }
    }
}

#[tool_handler(
    name = "garnish",
    instructions = "garnish: Statistics and figures for scientific results, from Arrow and Polars tables, without its window. get_document shows the session (sources, pipeline, views); \
command_reference lists every change apply_command can make (each is recorded and undoable with undo). \
check_pipeline checks a pipeline spec before it goes into the session with a set_pipeline command. \
save_session writes the session the app and the command line open."
)]
impl ServerHandler for Tools {}

/// Serves the tools over stdin/stdout until the client goes away.
pub async fn serve_stdio() -> Result<(), String> {
    use rmcp::ServiceExt as _;
    let service = Tools::default().serve(rmcp::transport::stdio()).await.map_err(|e| e.to_string())?;
    service.waiting().await.map_err(|e| e.to_string())?;
    Ok(())
}
