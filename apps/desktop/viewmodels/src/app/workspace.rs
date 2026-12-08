//! The workspace: its scripts, the types it offers, opening and closing tables.

use std::path::{Path, PathBuf};

use std::sync::Arc;

use garnish_core::Role;
use garnish_data::PortType;
use kitchen_client::{Caller, OpsFilter, Request, Runtime, RuntimeError};
use kitchen_contract::Type;
use serde_json::{Value, json};

use crate::calls::{Opened, Then};
use crate::{AppViewModel, ExampleKind, LoadedTable, QuickPlot};

/// Looking whether the raw file is still the one read.
#[derive(Clone)]
pub struct RawCheck {
    id: u64,
    path: String,
    read: Value,
    runtime: Arc<dyn Runtime>,
    caller: Caller,
}

impl RawCheck {
    /// The file as it is now (blocking: the runtime looks; a Zarr folder is walked). Null when it
    /// is gone or the runtime cannot say.
    pub fn run(&self) -> Value {
        crate::calls::app_call(
            self.runtime.as_ref(),
            &self.caller,
            "garnish.source.state",
            json!({ "path": self.path }),
        )
        .unwrap_or(Value::Null)
    }
}

impl AppViewModel {
    /// The project folder as garnish uses it (`.garnish/`, `results/`, `project.json`).
    pub fn layout(&self) -> kitchen_services::project::ProjectLayout {
        kitchen_services::project::ProjectLayout::new(&self.workspace, "garnish")
    }

    /// Directory where user `@garnish.op` Python scripts live.
    pub fn ops_dir(&self) -> PathBuf {
        self.layout().ops_dir()
    }

    /// Lists `.py` script files in `.garnish/ops/`.
    pub fn list_scripts(&self) -> Vec<PathBuf> {
        let dir = self.ops_dir();
        let Ok(rd) = std::fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut out: Vec<PathBuf> =
            rd.filter_map(Result::ok).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "py")).collect();
        out.sort();
        out
    }

    /// Saves a script into `.garnish/ops/<filename>` and refreshes runtime ops.
    pub fn save_script(&mut self, filename: &str, contents: &str) -> Result<PathBuf, String> {
        let dir = self.ops_dir();
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let path = dir.join(filename);
        std::fs::write(&path, contents).map_err(|e| e.to_string())?;
        self.status = format!("Saved {}", path.display());
        let _ = self.refresh();
        Ok(path)
    }

    /// An error when writing `path` here would touch the raw table (the file, or inside its
    /// folder). Tables and figures are written by the runtime, which checks again.
    pub(crate) fn protect_raw(&self, path: &Path) -> Result<(), String> {
        match self.raw_table.as_ref().and_then(|t| t.path.as_ref()) {
            Some(raw) if path == raw || path.starts_with(raw) => {
                Err(format!("{} is the raw table: it is never written (choose another name)", path.display()))
            }
            _ => Ok(()),
        }
    }

    /// Saves the table as it is now (Explore's steps done) as a new file, by the runtime; raw stays
    /// as it is, and open.
    pub fn save_table(&mut self, path: &Path) -> Result<(), String> {
        let loaded = self.active_table.as_ref().ok_or("No table open to save")?;
        self.protect_raw(path)?;
        let raw = self.raw_table.as_ref().and_then(|t| t.path.as_ref()).map(|p| p.display().to_string());
        let body = json!({ "table": loaded.handle, "path": path.display().to_string(), "raw": raw });
        self.call_app("garnish.table.save", body, Then::Saved { what: "Saved".into() });
        self.status = format!("Saving {}…", path.display());
        Ok(())
    }

    /// Context types currently offered by the active screen.
    pub fn offers(&self) -> Vec<Type> {
        let mut out = Vec::new();
        if self.active_table.is_some() {
            out.push(PortType::Table.contract());
        }
        if self.active_figure.is_some() {
            out.push(PortType::Figure.contract());
        }
        out
    }

    /// Asks the runtime again for the ops it offers (the answer comes off the UI thread).
    pub fn refresh(&mut self) -> Result<(), RuntimeError> {
        let offers = self.offers();
        let filter = if offers.is_empty() {
            OpsFilter::default()
        } else {
            OpsFilter { fillable_by: Some(offers), ..OpsFilter::default() }
        };
        self.call(Request::Ops { filter }, Then::Ops);
        Ok(())
    }

    /// Opens a table file or Zarr folder (the runtime reads it; Data shows it when it is open).
    pub fn open_path(&mut self, path: PathBuf) {
        let name =
            path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
        self.status = format!("Opening {name}…");
        self.call_open(path.display().to_string(), Opened::Raw { path: Some(path), example: None });
    }

    /// Opens one of the bundled datasets as the active table (the runtime has them by name).
    pub fn load_example(&mut self, kind: ExampleKind) {
        self.plot_kind = QuickPlot::Boxplot;
        self.status = format!("Loading {}…", kind.title());
        self.call_open(kind.path(), Opened::Raw { path: None, example: Some(kind) });
    }

    /// Closes the active table and returns Data to the homepage.
    pub fn close_table(&mut self) {
        self.cancel_open();
        self.raw_table = None;
        self.active_table = None;
        self.curation_steps.clear();
        self.curation_reports.clear();
        self.derived_columns.clear();
        self.active_example = None;
        self.selected_value_col = None;
        self.selected_group_col = None;
        self.active_figure = None;
        self.active_scene = None;
        self.status = "Ready".into();
        let _ = self.refresh();
        self.save_variables();
    }

    pub(crate) fn set_loaded_table(&mut self, loaded: LoadedTable, example: Option<ExampleKind>) {
        self.raw_table = Some(loaded.clone());
        self.samples.clear();
        self.curation_generation += 1;
        self.curation_steps.clear();
        self.curation_reports.clear();
        self.derived_columns.clear();
        self.apply_active_table(loaded, example);
    }

    /// The look at whether the raw file is still the one read (the view runs it off the UI thread,
    /// then [`Self::take_raw_check`]).
    pub fn raw_check(&self) -> Option<RawCheck> {
        let raw = self.raw_table.as_ref()?;
        if raw.source.is_null() {
            return None;
        }
        Some(RawCheck {
            id: raw.id,
            path: raw.opened.clone(),
            read: raw.source.clone(),
            runtime: self.runtime.clone(),
            caller: self.caller.clone(),
        })
    }

    /// Tells that the raw file changed outside the app, once for each change; whether it did.
    pub fn take_raw_check(&mut self, check: RawCheck, now: Value) -> bool {
        let Some(raw) = self.raw_table.as_ref().filter(|r| r.id == check.id) else { return false };
        if now == check.read {
            self.raw_changed = None;
            return false;
        }
        let gone = now.is_null();
        let told = Some((check.id, now));
        if self.raw_changed == told {
            return false;
        }
        let what = if !gone { "changed outside garnish" } else { "is no longer there" };
        self.error = Some(format!(
            "{} {what}. What you see is the table as it was read; open it again to use the file as it is now.",
            raw.name
        ));
        self.raw_changed = told;
        true
    }

    pub(crate) fn apply_active_table(&mut self, loaded: LoadedTable, example: Option<ExampleKind>) {
        let val_col = self
            .selected_value_col
            .as_ref()
            .filter(|name| loaded.columns.iter().any(|c| &c.name == *name && c.is_numeric))
            .cloned()
            .or_else(|| {
                loaded
                    .columns
                    .iter()
                    .find(|c| c.role == Role::Measure && c.is_numeric)
                    .or_else(|| loaded.columns.iter().find(|c| c.is_numeric))
                    .map(|c| c.name.clone())
            });
        let grp_col = self
            .selected_group_col
            .as_ref()
            .filter(|name| loaded.columns.iter().any(|c| &c.name == *name))
            .cloned()
            .or_else(|| {
                loaded
                    .columns
                    .iter()
                    .find(|c| c.role == Role::Group)
                    .or_else(|| loaded.columns.iter().find(|c| !c.is_numeric))
                    .or_else(|| loaded.columns.iter().find(|c| Some(&c.name) != val_col.as_ref()))
                    .map(|c| c.name.clone())
            });

        self.selected_value_col = val_col;
        self.selected_group_col = grp_col;
        self.active_table = Some(loaded);
        self.active_example = example;
        self.rebuild_figure();
        self.ensure_session_views();
        if self.session.analyses.is_empty() {
            self.new_analysis("garnish:welch_anova");
        }
        // The views draw the new table: their outputs are stale
        self.view_stamps.clear();
        let _ = self.refresh();
        self.save_variables();
    }
}
