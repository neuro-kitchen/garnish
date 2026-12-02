//! The session: palettes, the Statistics views and their checks.


use crate::session;
use crate::AppViewModel;

impl AppViewModel {
    /// Currently active colour palette.
    pub fn active_palette(&self) -> &session::PaletteSpec {
        self.palettes
            .iter()
            .find(|p| p.name == self.session.palette)
            .unwrap_or(&self.palettes[0])
    }

    /// Selects a palette by name.
    pub fn select_palette(&mut self, name: String) {
        self.session.palette = name.clone();
        self.status = format!("Palette set to {name}");
    }

    /// Adds (or replaces) a custom palette, saves it to `.garnish/palettes/`, and selects it.
    pub fn add_custom_palette(&mut self, palette: session::PaletteSpec) {
        let _ = session::save_custom_palette(&self.workspace, &palette);
        self.session.palette = palette.name.clone();
        if let Some(existing) = self.palettes.iter_mut().find(|p| p.name == palette.name) {
            *existing = palette;
        } else {
            self.palettes.push(palette);
        }
    }

    /// Ensures the Statistics dock has a sensible starting view when a table is open.
    pub fn ensure_session_views(&mut self) {
        let Some(loaded) = &self.active_table else {
            return;
        };
        self.session.source = Some(loaded.path.as_ref().map_or_else(|| loaded.name.clone(), |p| p.display().to_string()));
        if !self.session.views.is_empty() {
            return;
        }
        let num_cols: Vec<String> = loaded.columns.iter().filter(|c| c.is_numeric).map(|c| c.name.clone()).collect();
        let first = self.new_view(session::PlotKind::Box);
        self.session.views.push(first);
        if num_cols.len() >= 3 {
            // A PCA is a step that adds PC1, PC2; k-means adds cluster: the view is a scatter
            let mut v = self.new_view(session::PlotKind::Scatter);
            v.x = Some("PC1".into());
            v.y = Some("PC2".into());
            v.color_by = Some("cluster".into());
            v.groups = None;
            v.columns = num_cols;
            v.transforms = vec!["garnish:pca".into(), "garnish:kmeans".into()];
            v.test_id = String::new();
            self.session.views.push(v);
        }
        self.selected_view_id = self.session.views.first().map(|v| v.id).unwrap_or(0);
    }

    /// A new view of `kind` on the active table's chosen columns (not added).
    pub fn new_view(&mut self, kind: session::PlotKind) -> session::ViewDoc {
        let cols: Vec<(String, bool)> = self.active_table.as_ref().map(|t| t.columns.iter().map(|c| (c.name.clone(), c.is_numeric)).collect()).unwrap_or_default();
        let nums: Vec<String> = cols.iter().filter(|c| c.1).map(|c| c.0.clone()).collect();
        let id = self.next_stat_view_id.max(1);
        self.next_stat_view_id = id + 1;
        let y = self.selected_value_col.clone().or_else(|| nums.first().cloned());
        // A flow (a categorical source) starts as the correlation network of the measures: its
        // source and target are categories the person chooses
        let flow = kind.input("x").is_some_and(|r| r.kind == garnish_core::input::ColumnKind::Categorical);
        let x = if kind.numeric_x() { nums.iter().find(|n| Some(*n) != y.as_ref()).cloned() } else { None };
        let y = if flow { None } else { y };
        let groups = if kind.uses_groups() { self.selected_group_col.clone() } else { None };
        let test = match kind {
            session::PlotKind::Scatter => "garnish:correlation",
            session::PlotKind::Line => "garnish:linear_regression",
            session::PlotKind::Histogram => "garnish:shapiro_wilk",
            _ => "garnish:welch_anova",
        };
        let mut v = session::ViewDoc::new(id, kind);
        v.x = x;
        v.y = y;
        v.color_by = if kind.numeric_x() { self.selected_group_col.clone() } else { groups.clone() };
        v.groups = groups;
        v.columns = nums;
        v.test_id = test.into();
        v.draw_overlay = true;
        v
    }

    /// Adds a view of `kind` and selects it.
    pub fn add_stat_view(&mut self, kind: session::PlotKind) {
        let v = self.new_view(kind);
        self.selected_view_id = v.id;
        self.session.views.push(v);
    }

    /// Live `guide::assess` assumption checks for the active table and selected columns.
    pub fn current_data_checks(&self) -> Vec<garnish_operations::guide::DataCheckItem> {
        let (Some(loaded), Some(y)) = (&self.active_table, self.selected_value_col.as_deref()) else {
            return Vec::new();
        };
        garnish_operations::guide::compute_data_checks(&loaded.table, y, self.selected_group_col.as_deref())
    }
}
