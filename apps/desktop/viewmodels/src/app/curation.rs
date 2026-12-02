//! Curating the active table: its steps, the columns' roles, the chosen value and groups.

use garnish_core::{Role, CurationOpKind, CurationStep};

use crate::{LoadedTable, AppViewModel};

impl AppViewModel {
    /// Whether any non-destructive Polars curation step is currently enabled.
    pub fn has_active_curation(&self) -> bool {
        self.curation_steps.iter().any(|s| s.enabled)
    }

    /// Adds a non-destructive Polars curation step, recomputes the curated table, and returns its id.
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

    /// Re-runs the non-destructive Polars curation steps on `raw_table` and updates `active_table`.
    pub fn recompute_curated_table(&mut self) {
        let Some(raw) = self.raw_table.clone() else { return };
        let out = garnish_core::apply_curation(&raw.table, &self.curation_steps);
        self.curation_reports = out.reports;
        self.derived_columns = out.derived_columns;
        let curated = LoadedTable::from_table(raw.name.clone(), raw.path.clone(), raw.is_example, out.table);
        let ex = self.active_example;
        let active_count = self.curation_steps.iter().filter(|s| s.enabled).count();
        self.status = if active_count == 0 {
            format!("{} ({} rows · raw source)", curated.name, curated.preview.total_rows)
        } else {
            format!(
                "{}: {} → {} rows ({} active Polars op{})",
                curated.name,
                raw.preview.total_rows,
                curated.preview.total_rows,
                active_count,
                if active_count == 1 { "" } else { "s" }
            )
        };
        self.apply_active_table(curated, ex);
    }

    pub fn cycle_column_role(&mut self, col_name: &str) {
        if let Some(loaded) = &mut self.active_table {
            let mut meta = loaded.table.meta(col_name);
            meta.role = match meta.role {
                Role::Measure => Role::Group,
                Role::Group => Role::Id,
                Role::Id => Role::Other,
                Role::Other => Role::Measure,
            };
            let _ = loaded.table.set_meta(col_name, meta);
            loaded.refresh_columns();
        }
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
