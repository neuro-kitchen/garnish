//! Figures: the quick plot, its theme, saved and pinned figures, the quick pipeline.

use std::path::Path;

use garnish_plot::scene::Scene;
use serde_json::json;

use crate::calls::Then;
use garnish_plot::builder::{aes, figure, geom_bar, geom_boxplot, geom_line, geom_point, geom_violin, jitter};
use garnish_plot::{Drawing, ThemeName};

use crate::{AppViewModel, PipelineStep, QuickPlot, SavedFigure, StatOp};

impl AppViewModel {
    pub fn set_plot_kind(&mut self, kind: QuickPlot) {
        self.plot_kind = kind;
        self.rebuild_figure();
    }

    /// The journal style: every saved figure and chart is redrawn in it.
    pub fn set_figure_theme(&mut self, theme: ThemeName) {
        self.active_theme = theme;
        self.rebuild_figure();
        self.status = format!("Figure theme set to {theme:?}");
        let redraw: Vec<(usize, String, garnish_plot::Drawing)> = self
            .figures
            .iter()
            .map(|f| {
                let mut d = f.drawing.clone();
                d.set_theme(theme);
                (f.id, f.table.clone(), d)
            })
            .collect();
        for (figure, table, drawing) in redraw {
            let body = json!({ "table": table, "drawing": drawing });
            self.call_app("garnish.figure.scene", body, Then::Redrawn { figure, theme, drawing });
        }
    }

    /// The quick plot of the chosen measure by the chosen groups, and its checks: asked of the
    /// runtime (its scene and checks come back off the UI thread).
    pub fn rebuild_figure(&mut self) {
        self.quick_stamp += 1;
        let Some(loaded) = &self.active_table else {
            self.active_figure = None;
            self.active_scene = None;
            self.data_checks.clear();
            return;
        };
        let Some(y_col) = self.selected_value_col.as_deref() else {
            return;
        };
        let x_col = self.selected_group_col.as_deref().unwrap_or(y_col);

        let mut base = figure().aes(aes().x(x_col).y(y_col).color(x_col));
        base = match self.plot_kind {
            QuickPlot::Boxplot => {
                base + geom_boxplot().width(0.45).alpha(0.75)
                    + geom_point().position(jitter(0.10)).size(3.0).alpha(0.75)
            }
            QuickPlot::Violin => {
                base + geom_violin().width(0.6).alpha(0.65) + geom_point().position(jitter(0.08)).size(2.8).alpha(0.75)
            }
            QuickPlot::Points => base + geom_point().size(4.0).alpha(0.85),
            QuickPlot::Line => base + geom_line().size(2.0) + geom_point().size(3.5),
            QuickPlot::Bar => base + geom_bar().width(0.55).alpha(0.8),
        };
        let fig = base
            .title(&loaded.name)
            .x_label(&loaded.axis_label(x_col))
            .y_label(&loaded.axis_label(y_col))
            .theme(self.active_theme)
            .size(680.0, 440.0);
        let stamp = self.quick_stamp;
        let handle = loaded.handle.clone();
        let by = self.selected_group_col.clone();
        self.active_figure = Some(fig.clone());
        let checks = json!({ "table": handle, "y": y_col, "by": by });
        let scene = json!({ "table": handle, "drawing": Drawing::Figure(fig) });
        self.call_app("garnish.figure.scene", scene, Then::QuickScene { stamp });
        self.call_app("garnish.checks", checks, Then::Checks { stamp });
    }

    /// Takes the quick plot's scene; the first figure of an empty gallery is made from it.
    pub(crate) fn take_quick_scene(&mut self, scene: Scene) {
        self.active_scene = Some(scene.clone());
        let Some((name, handle)) = self.active_table.as_ref().map(|t| (t.name.clone(), t.handle.clone())) else {
            return;
        };
        let Some(fig) = self.active_figure.clone() else { return };
        if self.figures.is_empty() {
            let y_col = self.selected_value_col.clone().unwrap_or_default();
            let x_col = self.selected_group_col.clone().unwrap_or_else(|| y_col.clone());
            let id = self.next_figure_id;
            self.next_figure_id += 1;
            self.figures.push(SavedFigure {
                id,
                title: format!("{name} ({})", self.plot_kind.label()),
                subtitle: format!("{y_col} by {x_col} · {:?}", self.active_theme),
                theme: self.active_theme,
                drawing: Drawing::Figure(fig),
                table: handle,
                scene,
                view_id: None,
                view: None,
            });
            self.pinned_figures.push(id);
        }
    }

    /// Generates a new figure snapshot from the active table/settings and adds it to the Figures
    /// gallery and visualization container.
    pub fn add_generated_figure(&mut self) {
        let Some((loaded_name, table)) = self.active_table.as_ref().map(|t| (t.name.clone(), t.handle.clone())) else {
            return;
        };
        let (Some(fig), Some(scene)) = (self.active_figure.clone(), self.active_scene.clone()) else {
            return;
        };
        let y_col = self.selected_value_col.as_deref().unwrap_or("value");
        let x_col = self.selected_group_col.as_deref().unwrap_or(y_col);
        let id = self.next_figure_id;
        self.next_figure_id += 1;
        self.figures.push(SavedFigure {
            id,
            title: format!("Fig {id}: {loaded_name} ({})", self.plot_kind.label()),
            subtitle: format!("{y_col} by {x_col} · {:?}", self.active_theme),
            theme: self.active_theme,
            drawing: Drawing::Figure(fig),
            table,
            scene,
            view_id: None,
            view: None,
        });
        if !self.pinned_figures.contains(&id) {
            self.pinned_figures.push(id);
        }
        self.status = format!("Added Figure {id} to Figures");
    }

    /// Toggles whether a generated figure is shown in the right-hand visualization container.
    pub fn toggle_pin_figure(&mut self, id: usize) {
        if let Some(pos) = self.pinned_figures.iter().position(|&x| x == id) {
            self.pinned_figures.remove(pos);
        } else {
            self.pinned_figures.push(id);
        }
    }

    /// The shown figure (the quick plot when none is shown): its table and drawing.
    fn shown_drawing(&self) -> Result<(String, Drawing), String> {
        if let Some(fig) = self.shown_figure.and_then(|id| self.figures.iter().find(|f| f.id == id)) {
            return Ok((fig.table.clone(), fig.drawing.clone()));
        }
        let loaded = self.active_table.as_ref().ok_or("No table open to export")?;
        let fig = self.active_figure.as_ref().ok_or("No figure to export")?;
        Ok((loaded.handle.clone(), Drawing::Figure(fig.clone())))
    }

    /// Writes the shown figure to `path` (.svg, .pdf or .png), by the runtime; never over raw.
    pub fn export_figure(&mut self, path: &Path) -> Result<(), String> {
        self.protect_raw(path)?;
        let (table, drawing) = self.shown_drawing()?;
        let raw = self.raw_table.as_ref().and_then(|t| t.path.as_ref()).map(|p| p.display().to_string());
        let body = json!({ "table": table, "drawing": drawing, "path": path.display().to_string(), "raw": raw });
        self.call_app("garnish.figure.save", body, Then::Saved { what: "Exported".into() });
        self.status = format!("Exporting {}…", path.display());
        Ok(())
    }

    /// Downloads the shown figure as SVG (a browser page: it has no files of its own).
    pub fn download_figure(&mut self) -> Result<(), String> {
        let (table, drawing) = self.shown_drawing()?;
        self.call_app(
            "garnish.figure.svg",
            json!({ "table": table, "drawing": drawing }),
            Then::Download { name: "figure.svg".into() },
        );
        Ok(())
    }

    /// Adds a step to the Pipeline chain.
    pub fn add_pipeline_step(&mut self, op: StatOp) {
        let id = self.next_step_id;
        self.next_step_id += 1;
        self.pipeline.push(PipelineStep { id, op, last_headline: None });
        self.selected_step = Some(self.pipeline.len() - 1);
    }

    /// Removes a step from the Pipeline chain by index.
    pub fn remove_pipeline_step(&mut self, index: usize) {
        if index < self.pipeline.len() {
            self.pipeline.remove(index);
            self.selected_step = if self.pipeline.is_empty() { None } else { Some(index.min(self.pipeline.len() - 1)) };
        }
    }

    /// The next figure id.
    pub(crate) fn next_figure_id_bump(&mut self) -> usize {
        let id = self.next_figure_id;
        self.next_figure_id += 1;
        id
    }
}
