//! Figures: the quick plot, its theme, saved and pinned figures, the quick pipeline.

use std::path::Path;

use garnish_plot::builder::{aes, figure, geom_bar, geom_boxplot, geom_line, geom_point, geom_violin, jitter};
use garnish_plot::{Drawing, ThemeName};

use crate::{QuickPlot, StatOp, PipelineStep, SavedFigure, AppViewModel};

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
        for fig in &mut self.figures {
            let mut drawing = fig.drawing.clone();
            drawing.set_theme(theme);
            match drawing.scene(&fig.table) {
                Ok(scene) => {
                    fig.drawing = drawing;
                    fig.theme = theme;
                    fig.scene = scene;
                }
                Err(e) => self.error = Some(format!("{}: {e}", fig.title)),
            }
        }
    }

    pub fn rebuild_figure(&mut self) {
        let Some(loaded) = &self.active_table else {
            self.active_figure = None;
            self.active_scene = None;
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
            .x_label(&loaded.table.axis_label(x_col))
            .y_label(&loaded.table.axis_label(y_col))
            .theme(self.active_theme)
            .size(680.0, 440.0);

        if let Ok(built) = garnish_plot::build(&fig, &loaded.table) {
            let scene = garnish_plot::layout::layout(&built, &fig);
            self.active_figure = Some(fig.clone());
            self.active_scene = Some(scene.clone());
            // Keep the first figure auto-generated when the gallery is empty
            if self.figures.is_empty() {
                let id = self.next_figure_id;
                self.next_figure_id += 1;
                self.figures.push(SavedFigure {
                    id,
                    title: format!("{} ({})", loaded.name, self.plot_kind.label()),
                    subtitle: format!("{y_col} by {x_col} · {:?}", self.active_theme),
                            theme: self.active_theme,
                    drawing: Drawing::Figure(fig),
                    table: loaded.table.clone(),
                    scene,
                    view_id: None,
                    view: None,
                });
                self.pinned_figures.push(id);
            }
        }
    }

    /// Generates a new figure snapshot from the active table/settings and adds it to the Figures
    /// gallery and visualization container.
    pub fn add_generated_figure(&mut self) {
        let Some((loaded_name, table)) = self.active_table.as_ref().map(|t| (t.name.clone(), t.table.clone())) else {
            return;
        };
        self.rebuild_figure();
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

    /// Writes the shown figure (the quick plot when none is shown) to `path`: .svg, .pdf or .png.
    pub fn export_figure(&mut self, path: &Path) -> Result<(), String> {
        self.protect_raw(path)?;
        let shown = self.shown_figure.and_then(|id| self.figures.iter().find(|f| f.id == id));
        let svg = if let Some(fig) = shown {
            fig.drawing.svg(&fig.table)
        } else {
            let loaded = self.active_table.as_ref().ok_or("No table open to export")?;
            let fig = self.active_figure.as_ref().ok_or("No figure to export")?;
            garnish_plot::render_svg(fig, &loaded.table)
        }
        .map_err(|e| e.to_string())?;
        garnish_plot::export::write(&svg, path).map_err(|e| e.to_string())?;
        self.status = format!("Exported {}", path.display());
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
