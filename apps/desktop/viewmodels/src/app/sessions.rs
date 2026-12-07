//! Saving and opening a session: the table it reads, Explore's steps, the views, the analyses and
//! the saved figures. Opening reads and draws off the UI thread ([`SessionJob`]).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use garnish_plot::scene::Scene;
use kitchen_client::{Caller, Runtime};
use serde_json::{Value, json};

use crate::calls::{app_call, open_table};
use crate::session::{FigureDoc, SessionDoc};
use crate::{AppViewModel, ExampleKind, LoadedTable, SavedFigure};

/// Reading a session, its table and its figures (the runtime opens and draws them).
pub struct SessionJob {
    path: PathBuf,
    runtime: Arc<dyn Runtime>,
    caller: Caller,
}

/// A session read: its table, and its figures drawn.
pub struct OpenedSession {
    path: PathBuf,
    doc: SessionDoc,
    table: LoadedTable,
    example: Option<ExampleKind>,
    figures: Vec<SavedFigure>,
    /// What to tell: the table changed, figures that could not be drawn and why.
    problems: Vec<String>,
}

impl SessionJob {
    /// The session (blocking).
    pub fn run(self) -> Result<OpenedSession, String> {
        let doc = SessionDoc::load(&self.path)?;
        let source = doc.source.clone().ok_or("the session names no table")?;
        let mut problems = Vec::new();
        let example = ExampleKind::ALL.into_iter().find(|k| k.title() == source);
        let rt = self.runtime.as_ref();
        let (opened, path) = match example {
            Some(k) => (k.path(), None),
            None => {
                let path = self.path.parent().unwrap_or(Path::new("")).join(&source);
                (path.display().to_string(), Some(path))
            }
        };
        if let (Some(saved), Some(p)) = (&doc.source_state, &path) {
            let now =
                app_call(rt, &self.caller, "garnish.source.state", json!({ "path": opened })).unwrap_or(Value::Null);
            if &now != saved {
                problems.push(format!("{} changed since the session was saved: its results may differ", p.display()));
            }
        }
        let raw = open_table(rt, &self.caller, &opened, Value::Null)?;
        let table = LoadedTable::from_info(&raw, &opened, path, example.is_some());
        // As Explore curates: a step that fails is shown there, the rest run
        let curated = open_table(rt, &self.caller, &opened, serde_json::to_value(&doc.curation).unwrap_or_default())?;
        let mut figures = Vec::new();
        for f in &doc.figures {
            let drawn = || -> Result<SavedFigure, String> {
                let table = match &f.view {
                    Some(v) => {
                        let vt = app_call(
                            rt,
                            &self.caller,
                            "garnish.view.table",
                            json!({ "table": curated.id, "view": v }),
                        )?;
                        vt["id"].as_str().ok_or("the view's table was not made")?.to_string()
                    }
                    None => curated.id.clone(),
                };
                let out = app_call(
                    rt,
                    &self.caller,
                    "garnish.figure.scene",
                    json!({ "table": table, "drawing": f.drawing }),
                )?;
                let scene: Scene = serde_json::from_value(out["scene"].clone()).map_err(|e| e.to_string())?;
                Ok(SavedFigure {
                    id: f.id,
                    title: f.title.clone(),
                    subtitle: f.subtitle.clone(),
                    theme: f.drawing.theme(),
                    drawing: f.drawing.clone(),
                    table,
                    scene,
                    view_id: f.view.as_ref().map(|v| v.id),
                    view: f.view.clone(),
                })
            };
            match drawn() {
                Ok(f) => figures.push(f),
                Err(e) => problems.push(format!("{}: {e}", f.title)),
            }
        }
        Ok(OpenedSession { path: self.path, doc, table, example, figures, problems })
    }
}

impl AppViewModel {
    /// The session as it is now, Explore's steps and the saved figures in it.
    pub fn session_doc(&self) -> SessionDoc {
        let mut doc = self.session.clone();
        doc.source_state = self.raw_table.as_ref().map(|t| t.source.clone()).filter(|s| !s.is_null());
        doc.curation = self.curation_steps.clone();
        doc.figures = self
            .figures
            .iter()
            .map(|f| FigureDoc {
                id: f.id,
                title: f.title.clone(),
                subtitle: f.subtitle.clone(),
                view: f.view.clone(),
                drawing: f.drawing.clone(),
            })
            .chain(doc.figures)
            .collect();
        doc
    }

    /// Writes the session to `path`; a table in the same folder is named relative to it.
    pub fn save_session(&mut self, path: &Path) -> Result<(), String> {
        self.protect_raw(path)?;
        let mut doc = self.session_doc();
        if let (Some(source), Some(folder)) = (&doc.source, path.parent())
            && let Ok(beside) = Path::new(source).strip_prefix(folder)
        {
            doc.source = Some(beside.display().to_string());
        }
        doc.save(path)?;
        self.session_path = Some(path.to_path_buf());
        self.status = format!("Saved {}", path.display());
        Ok(())
    }

    /// The job that opens the session at `path` (the view runs it, then [`Self::take_session`]).
    pub fn session_job(&mut self, path: PathBuf) -> SessionJob {
        self.status = format!("Opening {}…", path.display());
        SessionJob { path, runtime: self.runtime.clone(), caller: self.caller.clone() }
    }

    /// Takes an opened session in place of the one open (or why it did not open: nothing changes).
    pub fn take_session(&mut self, opened: Result<OpenedSession, String>) {
        let o = match opened {
            Ok(o) => o,
            Err(e) => {
                self.status = "Could not open the session".into();
                self.error = Some(e);
                return;
            }
        };
        let next = |ids: &mut dyn Iterator<Item = usize>| ids.max().unwrap_or(0) + 1;
        let mut doc = o.doc;
        self.curation_steps = std::mem::take(&mut doc.curation);
        // Those that could not be drawn stay in the document, so saving it again keeps them
        self.next_figure_id = next(&mut doc.figures.iter().map(|f| f.id));
        doc.figures.retain(|f| !o.figures.iter().any(|d| d.id == f.id));
        self.next_curation_id = self.curation_steps.iter().map(|s| s.id).max().unwrap_or(0) + 1;
        self.next_stat_view_id = next(&mut doc.views.iter().map(|v| v.id));
        self.next_analysis_id = next(&mut doc.analyses.iter().map(|a| a.id));
        self.selected_view_id = doc.views.first().map_or(0, |v| v.id);
        self.selected_analysis_id = doc.analyses.first().map_or(0, |a| a.id);
        self.session = doc;
        self.session_path = Some(o.path);
        self.session_generation += 1;
        self.analysis_results.clear();
        self.view_outputs.clear();
        self.view_results.clear();
        self.view_pending.clear();
        if let Some(f) = o.figures.first() {
            self.active_theme = f.theme;
        }
        self.pinned_figures = o.figures.iter().map(|f| f.id).collect();
        self.shown_figure = o.figures.first().map(|f| f.id);
        self.figures = o.figures;
        self.selected_value_col = None;
        self.selected_group_col = None;
        self.active_example = o.example;
        self.raw_table = Some(o.table);
        self.recompute_curated_table();
        self.error = (!o.problems.is_empty()).then(|| o.problems.join("; "));
        self.status = "Session opened".into();
    }
}
