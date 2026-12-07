//! Curating the active table: its steps, the columns' roles, the chosen value and groups.

use garnish_core::{CurationOpKind, CurationStep, Role};

use kitchen_client::Request;
use serde_json::json;

use crate::AppViewModel;
use crate::calls::{Opened, Then};

impl AppViewModel {
    /// Whether any non-destructive curation step is currently enabled.
    pub fn has_active_curation(&self) -> bool {
        self.curation_steps.iter().any(|s| s.enabled)
    }

    /// Adds a non-destructive curation step, recomputes the curated table, and returns its id.
    pub fn add_curation_step(&mut self, kind: CurationOpKind) -> u64 {
        let id = self.next_curation_id;
        self.next_curation_id += 1;
        self.curation_steps.push(CurationStep { id, enabled: true, kind });
        self.recompute_curated_table();
        id
    }

    pub fn toggle_curation_step(&mut self, id: u64) {
        if let Some(step) = self.curation_steps.iter_mut().find(|s| s.id == id) {
            step.enabled = !step.enabled;
            self.recompute_curated_table();
        }
    }

    pub fn update_curation_step(&mut self, id: u64, kind: CurationOpKind) {
        if let Some(step) = self.curation_steps.iter_mut().find(|s| s.id == id) {
            step.kind = kind;
            self.recompute_curated_table();
        }
    }

    pub fn remove_curation_step(&mut self, id: u64) {
        self.curation_steps.retain(|s| s.id != id);
        self.recompute_curated_table();
    }

    pub fn move_curation_step(&mut self, idx: usize, delta: isize) {
        let next = idx as isize + delta;
        if next >= 0 && (next as usize) < self.curation_steps.len() {
            self.curation_steps.swap(idx, next as usize);
            self.recompute_curated_table();
        }
    }

    pub fn reset_curation(&mut self) {
        for s in &mut self.curation_steps {
            s.enabled = false;
        }
        self.recompute_curated_table();
    }

    /// Opens the raw table again with Explore's steps in the runtime (a new table there; raw is
    /// never changed); the active table becomes it when the runtime answers.
    pub fn recompute_curated_table(&mut self) {
        let Some(raw) = self.raw_table.as_ref() else { return };
        self.curation_generation += 1;
        let generation = self.curation_generation;
        let steps = serde_json::to_value(&self.curation_steps).unwrap_or_default();
        let opened = raw.opened.clone();
        self.status = format!("{}: running the steps…", raw.name);
        self.call(
            Request::TableOpen { path: opened.clone(), steps },
            Then::Open { opened, what: Opened::Curated { generation } },
        );
    }

    /// The next role of column `col_name` (Measure → Group → Id → Other), shown at once and kept
    /// by the runtime (in the open tables and their raw one).
    pub fn cycle_column_role(&mut self, col_name: &str) {
        let Some(loaded) = &mut self.active_table else { return };
        let Some(c) = loaded.columns.iter_mut().find(|c| c.name == col_name) else { return };
        c.role = match c.role {
            Role::Measure => Role::Group,
            Role::Group => Role::Id,
            Role::Id => Role::Other,
            Role::Other => Role::Measure,
        };
        let body = json!({ "table": loaded.handle, "column": col_name, "role": c.role });
        self.call_app("garnish.table.role", body, Then::Role);
    }

    pub fn set_value_col(&mut self, col: String) {
        self.selected_value_col = Some(col);
        self.rebuild_figure();
    }

    pub fn set_group_col(&mut self, col: String) {
        self.selected_group_col = Some(col);
        self.rebuild_figure();
    }
}
