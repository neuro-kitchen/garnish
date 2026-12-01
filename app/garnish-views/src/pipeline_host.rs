//! garnish's part of kitchen's Pipeline workspace ([`kitchen_pipeline::PipelineHost`]): its
//! operations (the runtime's `garnish:` catalog), the open table as the source, and runs through
//! the workbench (off the UI thread, the outputs into Analyses and back onto the nodes).

use std::sync::Arc;

use gpui_kit::assets::IconName;
use gpui_kit::{App, SharedString, WeakEntity, Window};
use kitchen_contract::{Catalog, Pipeline, Type};
use kitchen_pipeline::{ItemId, NodePreview, NodeState, PipelineDoc, PipelineHost, SourceOption};

use crate::{SharedVm, WorkbenchEvent};

/// The type of a table port.
const TABLE: &str = "table";

/// garnish's pipeline host.
pub struct GarnishPipeline {
    wb: SharedVm,
}

impl GarnishPipeline {
    /// The host over the window's workbench.
    pub fn new(wb: SharedVm) -> Self {
        Self { wb }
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
        let started = std::time::Instant::now();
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

    fn open(&self, item: &ItemId, _window: &mut Window, cx: &mut App) {
        if matches!(item, ItemId::Source(_)) {
            self.wb.update(cx, |_, cx| cx.emit(WorkbenchEvent::ShowData));
        }
    }
}
