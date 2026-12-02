//! The workspace: its scripts, the types it offers, opening and closing tables.

use std::path::{Path, PathBuf};

use garnish_core::Role;
use garnish_core::kitchen_table::mapped::SourceState;
use garnish_model::PortType;
use kitchen_client::{OpsFilter, RuntimeError};
use kitchen_contract::Type;

use crate::{ExampleKind, QuickPlot, LoadedTable, AppViewModel};

/// Looking whether the raw file is still the one read.
#[derive(Clone)]
pub struct RawCheck {
    id: u64,
    path: PathBuf,
    read: SourceState,
}

impl RawCheck {
    /// The file as it is now (blocking: a Zarr folder is walked).
    pub fn run(&self) -> Option<SourceState> {
        SourceState::of(&self.path)
    }
}

impl AppViewModel {
    /// Directory where user `@garnish.op` Python scripts live.
    pub fn ops_dir(&self) -> PathBuf {
        self.workspace.join(".garnish").join("ops")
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

    /// An error when writing `path` would touch the raw table.
    pub(crate) fn protect_raw(&self, path: &Path) -> Result<(), String> {
        match self.raw_table.as_ref().and_then(|t| t.path.as_ref()) {
            Some(raw) => garnish_io::protect_raw(raw, path).map_err(|e| e.to_string()),
            None => Ok(()),
        }
    }

    /// Saves the table as it is now (Explore's steps done) as a new file; raw stays as it is, and
    /// open.
    pub fn save_table(&mut self, path: &Path) -> Result<(), String> {
        let loaded = self.active_table.as_ref().ok_or("No table open to save")?;
        self.protect_raw(path)?;
        garnish_io::save_new_table(&loaded.table, path).map_err(|e| e.to_string())?;
        self.status = format!("Saved {}", path.display());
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

    /// Refreshes available ops from the runtime.
    pub fn refresh(&mut self) -> Result<(), RuntimeError> {
        let offers = self.offers();
        let filter = if offers.is_empty() {
            OpsFilter::default()
        } else {
            OpsFilter { fillable_by: Some(offers), ..OpsFilter::default() }
        };
        self.ops = self.runtime.ops(&self.caller, filter)?;
        Ok(())
    }

    /// Opens a real table file or Zarr folder from disk via `garnish-io`.
    pub fn open_path(&mut self, path: PathBuf) {
        let name =
            path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.display().to_string());
        let source = SourceState::of(&path);
        match garnish_io::open_table(&path, &garnish_io::variables(&self.workspace), &Default::default()) {
            Ok(table) => {
                if !self.opened_paths.contains(&path) {
                    self.opened_paths.insert(0, path.clone());
                }
                let loaded = LoadedTable::from_table(name.clone(), Some(path), false, table).read_at(source);
                self.set_loaded_table(loaded, None);
                self.status = format!("Opened {name}");
                self.error = None;
            }
            Err(e) => {
                self.error = Some(format!("{name}: {e}"));
                self.status = format!("Could not open {name}");
            }
        }
    }

    /// Loads one of the 3 bundled scientific datasets as the active table and figure.
    pub fn load_example(&mut self, kind: ExampleKind) {
        let Some(table) = kind.build_table() else {
            return;
        };
        let loaded = LoadedTable::from_table(kind.title().to_string(), None, true, table);
        self.plot_kind = match kind {
            ExampleKind::Iris => QuickPlot::Boxplot,
            ExampleKind::ToothGrowth => QuickPlot::Boxplot,
            ExampleKind::StudentSleep => QuickPlot::Boxplot,
        };
        self.set_loaded_table(loaded, Some(kind));
        self.status = format!("Loaded {}", kind.title());
        self.error = None;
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
        self.curation_steps.clear();
        self.curation_reports.clear();
        self.derived_columns.clear();
        self.apply_active_table(loaded, example);
    }

    /// The look at whether the raw file is still the one read (the view runs it off the UI thread,
    /// then [`Self::take_raw_check`]).
    pub fn raw_check(&self) -> Option<RawCheck> {
        let raw = self.raw_table.as_ref()?;
        Some(RawCheck { id: raw.id, path: raw.path.clone()?, read: raw.source? })
    }

    /// Tells that the raw file changed outside the app, once for each change; whether it did.
    pub fn take_raw_check(&mut self, check: RawCheck, now: Option<SourceState>) -> bool {
        let Some(raw) = self.raw_table.as_ref().filter(|r| r.id == check.id) else { return false };
        if now == Some(check.read) {
            self.raw_changed = None;
            return false;
        }
        let told = Some((check.id, now));
        if self.raw_changed == told {
            return false;
        }
        let what = if now.is_some() { "changed outside garnish" } else { "is no longer there" };
        self.error = Some(format!("{} {what}. What you see is the table as it was read; open it again to use the file as it is now.", raw.name));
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
