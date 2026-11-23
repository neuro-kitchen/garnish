//! Changes to a document, as data: applied by the app, the CLI and agents alike, recorded for undo,
//! and serialisable (an agent sends them as JSON; a log of them replays a session).

use garnish_pipeline::PipelineSpec;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::{Document, SessionError, SessionResult, ViewDoc};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "command", rename_all = "snake_case")]
pub enum Command {
    Rename {
        name: String,
    },
    AddSource {
        source: String,
    },
    RemoveSource {
        source: String,
    },
    SetPipeline {
        pipeline: PipelineSpec,
    },
    AddView {
        view: ViewDoc,
    },
    RemoveView {
        id: String,
    },
    /// A plugin's data for a view (`null` removes it).
    SetViewPluginData {
        view: String,
        plugin: String,
        data: serde_json::Value,
    },
}

impl Command {
    /// Applies the command and returns the one that undoes it.
    fn apply(self, document: &mut Document) -> SessionResult<Command> {
        Ok(match self {
            Command::Rename { name } => Command::Rename { name: std::mem::replace(&mut document.name, name) },
            Command::AddSource { source } => {
                document.sources.push(source.clone());
                Command::RemoveSource { source }
            }
            Command::RemoveSource { source } => {
                let at = document.sources.iter().position(|s| *s == source).ok_or(SessionError::NothingTo("remove"))?;
                document.sources.remove(at);
                Command::AddSource { source }
            }
            Command::SetPipeline { pipeline } => {
                pipeline.order().map_err(|e| SessionError::Invalid(e.to_string()))?;
                Command::SetPipeline { pipeline: std::mem::replace(&mut document.pipeline, pipeline) }
            }
            Command::AddView { view } => {
                if document.view(&view.id).is_some() {
                    return Err(SessionError::ViewExists(view.id));
                }
                let id = view.id.clone();
                document.views.push(view);
                Command::RemoveView { id }
            }
            Command::RemoveView { id } => {
                let at = document.views.iter().position(|v| v.id == id).ok_or(SessionError::NoView(id))?;
                Command::AddView { view: document.views.remove(at) }
            }
            Command::SetViewPluginData { view, plugin, data } => {
                let doc = document
                    .views
                    .iter_mut()
                    .find(|v| v.id == view)
                    .ok_or_else(|| SessionError::NoView(view.clone()))?;
                let before =
                    if data.is_null() { doc.plugins.remove(&plugin) } else { doc.plugins.insert(plugin.clone(), data) };
                Command::SetViewPluginData { view, plugin, data: before.unwrap_or(serde_json::Value::Null) }
            }
        })
    }
}

/// A document with its undo and redo history.
#[derive(Debug, Clone)]
pub struct Session {
    document: Document,
    undo: Vec<Command>,
    redo: Vec<Command>,
}

impl Session {
    pub fn new(document: Document) -> Self {
        Self { document, undo: Vec::new(), redo: Vec::new() }
    }

    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Applies `command`; on error the document is unchanged.
    pub fn apply(&mut self, command: Command) -> SessionResult<()> {
        let inverse = command.apply(&mut self.document)?;
        self.undo.push(inverse);
        self.redo.clear();
        Ok(())
    }

    pub fn undo(&mut self) -> SessionResult<()> {
        let command = self.undo.pop().ok_or(SessionError::NothingTo("undo"))?;
        let inverse = command.apply(&mut self.document)?;
        self.redo.push(inverse);
        Ok(())
    }

    pub fn redo(&mut self) -> SessionResult<()> {
        let command = self.redo.pop().ok_or(SessionError::NothingTo("redo"))?;
        let inverse = command.apply(&mut self.document)?;
        self.undo.push(inverse);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_command_undoes_and_redoes() {
        let mut session = Session::new(Document::new("a"));
        let view = ViewDoc { id: "v".into(), node: "input".into(), plugins: Default::default() };
        let commands = [
            Command::Rename { name: "b".into() },
            Command::AddSource { source: "x.f32".into() },
            Command::AddView { view },
            Command::SetViewPluginData { view: "v".into(), plugin: "p".into(), data: serde_json::json!({ "k": 1 }) },
            Command::RemoveView { id: "v".into() },
            Command::RemoveSource { source: "x.f32".into() },
        ];
        let mut states = vec![session.document().clone()];
        for command in commands {
            session.apply(command).unwrap();
            states.push(session.document().clone());
        }
        for state in states.iter().rev().skip(1) {
            session.undo().unwrap();
            assert_eq!(session.document(), state);
        }
        assert!(session.undo().is_err(), "nothing left to undo");
        for state in states.iter().skip(1) {
            session.redo().unwrap();
            assert_eq!(session.document(), state);
        }
    }

    #[test]
    fn a_failed_command_changes_nothing() {
        let mut session = Session::new(Document::new("a"));
        assert!(session.apply(Command::RemoveView { id: "nope".into() }).is_err());
        assert_eq!(session.document(), &Document::new("a"));
    }
}
