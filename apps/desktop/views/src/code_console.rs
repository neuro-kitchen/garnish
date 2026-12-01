//! Explore's code: one Python cell bound to the open table (R's console, not the Code workspace).
//! Write, Run (Ctrl+Enter), read its output under it; "Open in Code" goes to the full workspace
//! (scripts, commands, pipeline steps). The cell's input is the table as a Parquet file
//! (`input["table"]`) and its columns.

use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use kitchen_editor::{RunOutput, Script, ScriptMeta, default_runner};
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::{CodeLanguage, CodeView};

use crate::{SharedVm, WorkbenchEvent};

const STARTER: &str = "import json, sys\n\nimport polars as pl  # or pandas\n\ninput = json.load(sys.stdin)\nt = pl.read_parquet(input[\"table\"])\nprint(t.describe())\n";

/// The cell.
pub struct CodeConsole {
    wb: SharedVm,
    editor: Entity<CodeView>,
    running: bool,
    output: Option<Result<RunOutput, String>>,
}

impl CodeConsole {
    pub fn new(wb: SharedVm, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| CodeView::new(CodeLanguage::Python, STARTER, window, cx).editable(true));
        Self { wb, editor, running: false, output: None }
    }

    /// Runs the cell off the UI thread.
    fn run(&mut self, cx: &mut Context<Self>) {
        if self.running {
            return;
        }
        let code = self.editor.read(cx).text(cx);
        let prepared = self.wb.update(cx, |w, _| w.vm.console_input());
        let prepared = match prepared {
            Ok(p) => p,
            Err(e) => {
                self.output = Some(Err(e));
                cx.notify();
                return;
            }
        };
        self.running = true;
        cx.notify();
        let work = cx.background_spawn(async move {
            let (dir, input) = prepared.prepare()?;
            let path = dir.join("console.py");
            std::fs::write(&path, code).map_err(|e| e.to_string())?;
            let script = Script { path, language: CodeLanguage::Python, meta: ScriptMeta::default() };
            default_runner()(&script, &input)
        });
        cx.spawn(async move |this, cx| {
            let out = work.await;
            let _ = this.update(cx, |me, cx| {
                me.running = false;
                if let Ok(o) = &out {
                    let errors = o.errors.clone();
                    me.editor.update(cx, |e, cx| e.set_errors(errors, cx));
                }
                me.output = Some(out);
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for CodeConsole {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wb = self.wb.clone();
        let bar = h_flex()
            .flex_none()
            .h(px(32.0))
            .px(px(theme::SM))
            .gap(px(theme::XS))
            .items_center()
            .border_b_1()
            .border_color(color::border())
            .child(div().flex_1().min_w_0().truncate().text_xs().text_color(color::text_muted()).child("Python · input[\"table\"] is the open table"))
            .child(Button::new("console-run").primary().xsmall().icon(Icon::new(IconName::Play)).label(if self.running { "Running…" } else { "Run" }).tooltip("Run the cell (Ctrl+Enter)").disabled(self.running).on_click(cx.listener(|this, _, _, cx| this.run(cx))))
            .child(Button::new("console-open-code").ghost().xsmall().icon(Icon::new(IconName::ExternalLink)).tooltip("Open the Code workspace").on_click(move |_, _, cx| wb.update(cx, |_, cx| cx.emit(WorkbenchEvent::ShowCode))));
        let out = self.output.as_ref().map(|o| match o {
            Ok(o) => v_flex()
                .gap(px(2.0))
                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(if o.ok { color::success() } else { color::danger() }).child(if o.ok { "Finished" } else { "Failed" }))
                .children(o.stdout.lines().map(|l| div().text_xs().font_family(theme::fonts::MONO).text_color(color::text()).child(l.to_string())).collect::<Vec<_>>())
                .children(o.stderr.lines().map(|l| div().text_xs().font_family(theme::fonts::MONO).text_color(color::danger()).child(l.to_string())).collect::<Vec<_>>())
                .into_any_element(),
            Err(e) => div().text_xs().text_color(color::danger()).child(e.clone()).into_any_element(),
        });
        v_flex()
            .size_full()
            .min_h_0()
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                if k.key == "enter" && (k.modifiers.control || k.modifiers.platform) {
                    this.run(cx);
                    cx.stop_propagation();
                }
            }))
            .child(bar)
            .child(div().flex_1().min_h(px(200.0)).w_full().bg(color::canvas()).child(self.editor.clone()))
            .child(
                v_flex()
                    .id("console-output")
                    .flex_none()
                    .h(px(180.0))
                    .overflow_y_scroll()
                    .p(px(theme::SM))
                    .gap(px(2.0))
                    .border_t_1()
                    .border_color(color::border())
                    .bg(color::panel())
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text_muted()).child("OUTPUT"))
                    .when(out.is_none() && !self.running, |d| d.child(div().text_xs().text_color(color::text_muted()).child("Run the cell to see its output here.")))
                    .children(out),
            )
    }
}
