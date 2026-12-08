//! garnish's part of kitchen's Pipeline workspace ([`kitchen_pipeline::PipelineHost`]): its
//! operations (the runtime's `garnish:` catalog), the open table as the source, and runs through
//! the workbench (off the UI thread, the outputs into Analyses and back onto the nodes).

use std::cell::RefCell;
use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::{AnyView, App, AppContext as _, Entity, SharedString, WeakEntity, Window};
use kitchen_contract::{Catalog, Pipeline, Type};
use kitchen_pipeline::{ItemId, NodePreview, NodeState, PipelineDoc, PipelineHost, SourceOption};

use crate::screens::pipeline::figure::FigureEditor;
use crate::{SharedVm, WorkbenchEvent};

/// The type of a table port.
const TABLE: &str = "table";

/// garnish's pipeline host.
pub struct GarnishPipeline {
    wb: SharedVm,
    /// The inspected Figure node's settings, by node and view.
    figure: RefCell<Option<(String, usize, Entity<FigureEditor>)>>,
}

impl GarnishPipeline {
    /// The host over the window's workbench.
    pub fn new(wb: SharedVm) -> Self {
        Self { wb, figure: RefCell::new(None) }
    }

    /// A first pipeline: the open table as its source.
    pub fn starting_pipeline(wb: &SharedVm, cx: &App) -> Pipeline {
        let mut p = Pipeline::new("garnish");
        if wb.read(cx).vm.active_table.is_some() {
            p.sources.insert(TABLE.into(), Type::new(TABLE));
        }
        p
    }
}

impl PipelineHost for GarnishPipeline {
    fn catalog(&self, cx: &App) -> Arc<Catalog> {
        Arc::new(self.wb.read(cx).vm.catalog())
    }

    fn sources(&self, cx: &App) -> Vec<SourceOption> {
        let vm = &self.wb.read(cx).vm;
        vm.active_table
            .as_ref()
            .map(|t| {
                vec![SourceOption {
                    name: TABLE.into(),
                    title: format!("The open table: {}", t.name).into(),
                    ty: Type::new(TABLE),
                }]
            })
            .unwrap_or_default()
    }

    fn describe_source(&self, _name: &str, ty: &Type, cx: &App) -> Option<SharedString> {
        if ty.as_str() != TABLE {
            return None;
        }
        let vm = &self.wb.read(cx).vm;
        Some(match &vm.active_table {
            Some(t) => format!("{} · {} rows", t.name, t.preview.total_rows).into(),
            None => "no table open".into(),
        })
    }

    fn family_icon(&self, family: &str) -> IconName {
        match family.to_ascii_lowercase().as_str() {
            f if f.contains("plot") || f.contains("figure") => IconName::ChartColumn,
            f if f.contains("cluster") || f.contains("pca") || f.contains("reduce") => IconName::Shapes,
            _ => IconName::Sigma,
        }
    }

    fn quick_ops(&self, _cx: &App) -> Vec<String> {
        ["garnish:describe", "garnish:ttest", "garnish:anova", "garnish:kruskal", "garnish:tukey_hsd", "garnish:pca"]
            .map(String::from)
            .to_vec()
    }

    fn name(&self) -> SharedString {
        "garnish".into()
    }

    fn run_label(&self) -> SharedString {
        "Run pipeline".into()
    }

    fn run(&self, pipeline: Pipeline, doc: WeakEntity<PipelineDoc>, _window: &mut Window, cx: &mut App) {
        let job = self.wb.update(cx, |w, cx| {
            let job = w.vm.pipeline_run_job(pipeline.clone());
            if job.is_ok() {
                w.busy = true;
            }
            cx.notify();
            job
        });
        let job = match job {
            Ok(j) => j,
            Err(why) => {
                let _ = doc.update(cx, |d, cx| {
                    d.clear_results(cx);
                    d.set_status(why, cx);
                });
                return;
            }
        };
        let started = web_time::Instant::now();
        let task = cx.background_executor().spawn(async move { job.run() });
        let wb = self.wb.clone();
        cx.spawn(async move |cx| {
            let outcome = task.await;
            let elapsed_ms = started.elapsed().as_secs_f64() * 1000.0;
            let _ = wb.update(cx, |w, cx| {
                w.vm.take_pipeline(&outcome);
                w.busy = false;
                cx.notify();
            });
            let _ = doc.update(cx, |d, cx| {
                let per_node_ms = elapsed_ms / (pipeline.nodes.len().max(1) as f64);
                for id in pipeline.nodes.keys() {
                    let state = match &outcome.error {
                        Some(why) if outcome.line(id).is_none() => NodeState::Failed(why.clone()),
                        _ => NodeState::Done { ms: per_node_ms },
                    };
                    d.set_state(id, state, cx);
                }
                // Each output's line on the node that makes it
                for (name, e) in &pipeline.outputs {
                    if let Some(line) = outcome.line(name)
                        && e.port.is_some()
                    {
                        d.set_preview(&e.node, NodePreview::Text(line.into()), cx);
                    }
                }
                let status = match &outcome.error {
                    Some(why) => format!("Failed: {why}"),
                    None => format!("Finished: {} result(s), in Analyses", outcome.outputs.len()),
                };
                d.set_status(status, cx);
            });
        })
        .detach();
    }

    fn hides_param(&self, op: &str, _param: &str) -> bool {
        op == "garnish:plot"
    }

    fn node_editor(&self, id: &str, doc: &Entity<PipelineDoc>, _window: &mut Window, cx: &mut App) -> Option<AnyView> {
        let node = doc.read(cx).pipeline().nodes.get(id).filter(|n| n.op == "garnish:plot")?.clone();
        let view = self.wb.update(cx, |w, _| w.vm.edit_pipeline_figure(id, &node.params));
        let mut kept = self.figure.borrow_mut();
        if let Some((n, v, editor)) = kept.as_ref()
            && n == id
            && *v == view
        {
            return Some(editor.clone().into());
        }
        let (wb, doc, name) = (self.wb.clone(), doc.clone(), id.to_string());
        let editor = cx.new(|cx| FigureEditor::new(wb, doc, name, view, cx));
        *kept = Some((id.to_string(), view, editor.clone()));
        Some(editor.into())
    }

    fn open(&self, item: &ItemId, _window: &mut Window, cx: &mut App) {
        if matches!(item, ItemId::Source(_)) {
            self.wb.update(cx, |_, cx| cx.emit(WorkbenchEvent::ShowData));
        }
    }
}

/// Adds the script at `path` to the pipeline: a node reading the last step that gives a table
/// (else the open table), its first result kept.
pub(crate) fn add_script(
    doc: &mut PipelineDoc,
    path: &std::path::Path,
    cx: &mut gpui_kit::Context<PipelineDoc>,
) -> Result<(), String> {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("script");
    let id = format!("script:{stem}");
    let Some(op) = doc.catalog().get(&id).cloned() else {
        return Err(format!(
            "{stem} is not a pipeline step: mark its function with @garnish.op and fix what the Code workspace shows"
        ));
    };
    doc.edit(cx, |g, catalog| {
        let x = g.pipeline.nodes.len() as f32;
        // The last table nothing reads yet
        let from = g
            .pipeline
            .nodes
            .iter()
            .filter(|(n, _)| !g.pipeline.edges.iter().any(|e| &e.0.node == *n))
            .filter_map(|(n, node)| {
                let out = catalog.get(&node.op)?.outputs.iter().find(|p| p.ty.as_str() == TABLE)?;
                Some(kitchen_contract::Endpoint::port(n.clone(), out.name.clone()))
            })
            .next_back()
            .or_else(|| {
                g.pipeline
                    .sources
                    .iter()
                    .find(|(_, t)| t.as_str() == TABLE)
                    .map(|(n, _)| kitchen_contract::Endpoint::source(n.clone()))
            });
        let node = g.add_node(&op, (80.0 + 240.0 * x, 120.0));
        if let (Some(from), Some(input)) = (from, op.inputs.iter().find(|p| p.ty.as_str() == TABLE)) {
            g.pipeline.connect(from, kitchen_contract::Endpoint::port(node.clone(), input.name.clone()));
        }
        g.add_output(&ItemId::Node(node), 0, catalog);
        Ok(())
    })
    .map(|_| ())
    .ok_or_else(|| "The step was not added".to_string())
}
