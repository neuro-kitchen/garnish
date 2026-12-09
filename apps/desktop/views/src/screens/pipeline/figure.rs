//! The Figure node's section in the Pipeline inspector: a preview, the theme, and the settings
//! Statistics shows ([`PlotSettingsPanel`]). A change is written into the node's `view` parameter.

use gpui::component::v_flex;
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, IntoElement, ParentElement as _, Render, SharedString, Styled as _, Subscription,
    Window, div, px,
};
use kitchen_contract::ParamValue;
use kitchen_pipeline::PipelineDoc;
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::MenuSelect;
use lienzo::ThemeName;

use crate::ui::plot::settings::PlotSettingsPanel;
use crate::{SharedVm, Workbench};

const THEMES: [(ThemeName, &str); 6] = [
    (ThemeName::Light, "Light"),
    (ThemeName::Dark, "Dark"),
    (ThemeName::Nature, "Nature"),
    (ThemeName::Science, "Science"),
    (ThemeName::Cell, "Cell"),
    (ThemeName::Minimal, "Minimal"),
];

/// The Figure node's settings.
pub struct FigureEditor {
    wb: SharedVm,
    doc: Entity<PipelineDoc>,
    node: String,
    view: usize,
    settings: Entity<PlotSettingsPanel>,
    /// The settings as the node keeps them (none: as first shown).
    written: Option<String>,
    _subs: Vec<Subscription>,
}

impl FigureEditor {
    pub fn new(wb: SharedVm, doc: Entity<PipelineDoc>, node: String, view: usize, cx: &mut Context<Self>) -> Self {
        let settings = cx.new(|cx| PlotSettingsPanel::new_for_view(wb.clone(), view, cx));
        let written = wb.read(cx).vm.pipeline_figure().and_then(|f| serde_json::to_string(&f.settings()).ok());
        let subs = vec![
            cx.observe(&wb, |this, _, cx| {
                this.write(cx);
                cx.notify();
            }),
            cx.subscribe(&doc, |this, _, e: &kitchen_pipeline::DocEvent, cx| {
                if *e == kitchen_pipeline::DocEvent::Changed {
                    this.reach(cx);
                }
            }),
        ];
        let me = Self { wb, doc, node, view, settings, written, _subs: subs };
        // After the inspector's own drawing
        cx.spawn(async move |this, cx| {
            let _ = this.update(cx, |this, cx| {
                this.reach(cx);
                Workbench::refresh_views(&this.wb, cx);
            });
        })
        .detach();
        me
    }

    /// Writes the settings into the node, when a person changed them.
    fn write(&mut self, cx: &mut Context<Self>) {
        let Some(f) = self.wb.read(cx).vm.pipeline_figure().filter(|f| f.node == self.node && f.view.id == self.view)
        else {
            return;
        };
        let Ok(text) = serde_json::to_string(&f.settings()) else { return };
        if self.written.as_ref() == Some(&text) {
            return;
        }
        self.written = Some(text.clone());
        let node = self.node.clone();
        let doc = self.doc.clone();
        cx.defer(move |cx| {
            doc.update(cx, |d, cx| {
                d.edit(cx, |g, _| {
                    g.set_param(&node, "view", Some(ParamValue::Text(text)));
                    // The settings are the figure now
                    g.set_param(&node, "spec", None);
                    g.set_param(&node, "steps", None);
                    Ok(())
                });
            });
        });
        let wb = self.wb.clone();
        cx.defer(move |cx| Workbench::refresh_views(&wb, cx));
    }

    /// Reads the table that reaches the node, when a step makes it: the columns it offers.
    fn reach(&mut self, cx: &mut Context<Self>) {
        let pipeline = self.doc.read(cx).pipeline().clone();
        let job = self.wb.update(cx, |w, _| {
            let part = w.vm.pipeline_figure_upstream(&pipeline)?;
            let name = part.outputs.keys().next()?.clone();
            // The reached table is opened in the runtime: the figure is drawn there
            w.vm.pipeline_run_job(part).ok().map(|j| j.open_output(&name))
        });
        let Some(job) = job else { return };
        let task = cx.background_spawn(async move { job.run() });
        let (wb, node) = (self.wb.clone(), self.node.clone());
        cx.spawn(async move |_, cx| {
            let outcome = task.await;
            let table = outcome.opened.and_then(Result::ok);
            let _ = wb.update(cx, |w, cx| {
                w.vm.status = "Ready".into();
                w.vm.take_pipeline_figure_table(&node, table);
                cx.notify();
            });
            let _ = cx.update(|cx| Workbench::refresh_views(&wb, cx));
        })
        .detach();
    }
}

impl Render for FigureEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vm = &self.wb.read(cx).vm;
        let spec_only = self.doc.read(cx).pipeline().nodes.get(&self.node).is_some_and(|n| {
            let set = |k: &str| matches!(n.params.get(k), Some(ParamValue::Text(s)) if !s.trim().is_empty());
            set("spec")
        });
        let out = vm.view_output(self.view);
        let scene = out.and_then(|o| o.scene.clone());
        let error = out.and_then(|o| o.error.clone());
        let current = vm.pipeline_figure().map(|f| f.theme);
        let at = THEMES.iter().position(|(t, _)| Some(*t) == current);
        let wb = self.wb.clone();
        let names: Vec<SharedString> = THEMES.iter().map(|(_, n)| SharedString::from(*n)).collect();
        let theme_menu = MenuSelect::new("pipeline-figure-theme", names, at, move |i, _, cx| {
            let Some((t, _)) = THEMES.get(i) else { return };
            wb.update(cx, |w, cx| {
                w.vm.set_pipeline_figure_theme(*t);
                cx.notify();
            });
        });
        v_flex()
            .w_full()
            .gap(px(theme::SM))
            .when(spec_only, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(color::text_muted())
                        .child("This figure was saved as it is. Changing a setting below replaces it."),
                )
            })
            .when_some(scene, |d, s| {
                d.child(div().w_full().h(px(200.0)).child(crate::ui::plot::canvas::scene_canvas(&s)))
            })
            .when_some(error, |d, e| d.child(div().text_xs().text_color(color::danger()).child(e)))
            .child(
                v_flex()
                    .gap(px(2.0))
                    .child(div().text_xs().text_color(color::text_muted()).child("Theme"))
                    .child(theme_menu),
            )
            .child(self.settings.clone())
    }
}
