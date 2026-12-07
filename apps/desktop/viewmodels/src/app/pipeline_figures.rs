//! A pipeline's Figure node edited with the same settings as a Statistics view. The view lives here
//! while the node is inspected; the node keeps it as [`FigureSettings`] in its `view` parameter.

use std::collections::BTreeMap;

use kitchen_contract::{Endpoint, ParamValue, Pipeline};

use crate::AppViewModel;
use crate::session::{FigureSettings, PaletteSpec, PlotKind, ViewDoc};

/// A Figure node being edited.
#[derive(Debug, Clone)]
pub struct PipelineFigure {
    /// The node.
    pub node: String,
    pub view: ViewDoc,
    pub palette: PaletteSpec,
    pub theme: garnish_plot::ThemeName,
    /// The runtime's table reaching the node, when an earlier step makes it.
    pub(crate) table: Option<String>,
    /// What makes that table, and the same when it was read last.
    pub(crate) upstream: Option<u64>,
}

impl AppViewModel {
    /// The Figure node being edited.
    pub fn pipeline_figure(&self) -> Option<&PipelineFigure> {
        self.pipeline_figure.as_ref()
    }

    /// Edits node `node` with its `params`: its settings, or a first figure of the open table. The
    /// view's id. Nothing changes when its settings are the ones shown.
    pub fn edit_pipeline_figure(&mut self, node: &str, params: &BTreeMap<String, ParamValue>) -> usize {
        let text = match params.get("view") {
            Some(ParamValue::Text(s)) => s.as_str(),
            _ => "",
        };
        let saved: Option<FigureSettings> = serde_json::from_str(text).ok();
        if let Some(f) = &self.pipeline_figure
            && f.node == node
            && saved.as_ref().is_none_or(|s| {
                // The node may keep another id (a pipeline opened again)
                let mut s = s.clone();
                s.view.id = f.view.id;
                s == f.settings()
            })
        {
            return f.view.id;
        }
        let same_node = self.pipeline_figure.take().filter(|f| f.node == node);
        let (mut view, palette, theme) = match saved {
            Some(s) => (s.view, s.palette, s.theme),
            None => (self.new_view(PlotKind::Box), self.active_palette().clone(), self.active_theme),
        };
        // Its own id here: a saved one may be a Statistics view's
        view.id = match &same_node {
            Some(f) => f.view.id,
            None => {
                let id = self.next_stat_view_id.max(1);
                self.next_stat_view_id = id + 1;
                id
            }
        };
        let id = view.id;
        let (table, upstream) = same_node.map(|f| (f.table, f.upstream)).unwrap_or_default();
        self.pipeline_figure = Some(PipelineFigure { node: node.to_string(), view, palette, theme, table, upstream });
        self.view_stamps.remove(&id);
        id
    }

    /// The palette view `id` draws with.
    pub fn palette_of(&self, id: usize) -> &PaletteSpec {
        match &self.pipeline_figure {
            Some(f) if f.view.id == id => &f.palette,
            _ => self.active_palette(),
        }
    }

    /// Chooses the palette of view `id` (a Figure node has its own).
    pub fn select_view_palette(&mut self, id: usize, name: String) {
        let found = self.palettes.iter().find(|p| p.name == name).cloned();
        match (&mut self.pipeline_figure, found) {
            (Some(f), Some(p)) if f.view.id == id => f.palette = p,
            _ => self.select_palette(name),
        }
    }

    /// Sets the Figure node's theme.
    pub fn set_pipeline_figure_theme(&mut self, theme: garnish_plot::ThemeName) {
        if let Some(f) = &mut self.pipeline_figure {
            f.theme = theme;
            let id = f.view.id;
            self.view_stamps.remove(&id);
        }
    }

    /// View `id`: a Statistics one, or the Figure node's.
    pub fn view(&self, id: usize) -> Option<&ViewDoc> {
        self.pipeline_figure
            .as_ref()
            .map(|f| &f.view)
            .filter(|v| v.id == id)
            .or_else(|| self.session.views.iter().find(|v| v.id == id))
    }

    /// The part of `pipeline` that makes the table reaching the Figure node, as a pipeline of its
    /// own, when a step makes it and it was not read yet. `None`: the node reads the open table.
    pub fn pipeline_figure_upstream(&mut self, pipeline: &Pipeline) -> Option<Pipeline> {
        use std::hash::{Hash as _, Hasher as _};
        let table_id = self.active_table.as_ref().map(|t| t.id);
        let f = self.pipeline_figure.as_mut()?;
        let from = pipeline.edges.iter().find(|e| e.1.node == f.node).map(|e| e.0.clone())?;
        if from.port.is_none() {
            (f.table, f.upstream) = (None, None);
            return None;
        }
        let part = upstream_of(pipeline, &from);
        let mut h = std::collections::hash_map::DefaultHasher::new();
        serde_json::to_string(&part).unwrap_or_default().hash(&mut h);
        table_id.hash(&mut h);
        let stamp = h.finish();
        if f.upstream == Some(stamp) {
            return None;
        }
        f.upstream = Some(stamp);
        Some(part)
    }

    /// Takes the table reaching node `node` (the runtime's id of it).
    pub fn take_pipeline_figure_table(&mut self, node: &str, table: Option<String>) {
        if let Some(f) = self.pipeline_figure.as_mut().filter(|f| f.node == node) {
            f.table = table;
            let id = f.view.id;
            self.view_stamps.remove(&id);
            self.view_pending.remove(&id);
        }
    }
}

impl PipelineFigure {
    /// What the node keeps.
    pub fn settings(&self) -> FigureSettings {
        FigureSettings { view: self.view.clone(), palette: self.palette.clone(), theme: self.theme }
    }
}

/// The nodes `from` needs, with `from` as the only output.
fn upstream_of(pipeline: &Pipeline, from: &Endpoint) -> Pipeline {
    let mut keep = std::collections::BTreeSet::from([from.node.clone()]);
    loop {
        let more: Vec<String> = pipeline
            .edges
            .iter()
            .filter(|e| keep.contains(&e.1.node) && !keep.contains(&e.0.node))
            .map(|e| e.0.node.clone())
            .collect();
        if more.is_empty() {
            break;
        }
        keep.extend(more);
    }
    let mut part = pipeline.clone();
    part.nodes.retain(|id, _| keep.contains(id));
    part.sources.retain(|id, _| keep.contains(id));
    part.edges.retain(|e| keep.contains(&e.1.node));
    part.outputs = BTreeMap::from([("reached".to_string(), from.clone())]);
    // Moving a node is not a change
    part.layout = Default::default();
    for n in part.nodes.values_mut() {
        n.at = None;
    }
    part
}
