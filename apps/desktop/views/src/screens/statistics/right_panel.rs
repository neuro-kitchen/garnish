//! Right contextual panels for Statistics: Results, Plot Settings, For the paper, Explain, Session.

use garnish_app_viewmodels::session::{ViewDoc, build_paper_report};
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Icon, Sizable as _, v_flex};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px,
};
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::{MenuSelect, TextView};

use super::{RightTab, StatisticsWorkspace, caps, field};
use crate::render_table_grid;

impl StatisticsWorkspace {
    /// A block of text for the paper, with its copy button shown on hover.
    fn copy_block(
        &self,
        key: &'static str,
        title: &'static str,
        text: String,
        mono: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let group: SharedString = format!("st-copy-{key}").into();
        let copied = self.copied == Some(key);
        let t = text.clone();
        v_flex()
            .gap(px(theme::XS))
            .child(caps(title))
            .child(
                div()
                    .group(group.clone())
                    .relative()
                    .p(px(theme::SM))
                    .pr(px(32.0))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS))
                    .text_xs()
                    .text_color(color::text())
                    .when(mono, |d| d.font_family(theme::fonts::MONO))
                    .child(text)
                    .child(
                        div()
                            .absolute()
                            .top(px(4.0))
                            .right(px(4.0))
                            .when(!copied, |d| d.invisible().group_hover(group.clone(), |s| s.visible()))
                            .child(
                                Button::new(SharedString::from(format!("st-copy-btn-{key}")))
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(if copied { IconName::Check } else { IconName::Copy }))
                                    .tooltip(if copied { "Copied" } else { "Copy" })
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(t.clone()));
                                        this.copied = Some(key);
                                        cx.notify();
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn right_panel(&mut self, view: Option<&ViewDoc>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let tab = self.right?;
        let view = view.cloned();
        let op_title = |id: &str| garnish_app_viewmodels::op_title(id);
        let (title, body): (String, AnyElement) = match tab {
            RightTab::Variables => {
                let (a, providers) = {
                    let vm = &self.wb.read(cx).vm;
                    (vm.selected_analysis().cloned()?, vm.available_providers())
                };
                let id = a.id;
                let inputs = self.inputs(&a, cx);
                let options = self.options(&a);
                let prov_at = providers.iter().position(|p| *p == a.provider).or(Some(0));
                let (wb_p, prov_list) = (self.wb.clone(), providers.clone());
                let provider = MenuSelect::new(
                    SharedString::from(format!("st-prov-r-{id}")),
                    providers.into_iter().map(SharedString::from).collect(),
                    prov_at,
                    move |i, _, cx| {
                        if let Some(p) = prov_list.get(i).cloned() {
                            wb_p.update(cx, |w, cx| {
                                w.vm.edit_analysis(id, move |a| a.provider = p);
                                cx.notify();
                            });
                        }
                    },
                );
                let content = v_flex()
                    .w_full()
                    .gap(px(14.0))
                    .child(
                        v_flex()
                            .gap(px(8.0))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::text())
                                    .child("Connected variables"),
                            )
                            .child(inputs),
                    )
                    .children(options.map(|o| {
                        v_flex()
                            .pt(px(12.0))
                            .gap(px(8.0))
                            .border_t_1()
                            .border_color(color::border())
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::text())
                                    .child("Test parameters"),
                            )
                            .child(o)
                    }))
                    .child(
                        v_flex()
                            .pt(px(12.0))
                            .gap(px(8.0))
                            .border_t_1()
                            .border_color(color::border())
                            .child(field("Provider", provider.into_any_element())),
                    )
                    .into_any_element();
                (a.title(), content)
            }
            RightTab::Results => {
                let vm = &self.wb.read(cx).vm;
                let a = vm.selected_analysis().cloned()?;
                let res: AnyElement = match vm.analysis_result(a.id).cloned() {
                    Some(Ok(e)) => v_flex()
                        .gap(px(theme::SM))
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::fonts::MONO)
                                .text_color(color::accent_mark())
                                .child(e.headline.clone()),
                        )
                        .children(
                            e.grid.as_ref().map(|g| div().h(px(260.0)).child(render_table_grid("st-res-grid", g))),
                        )
                        .into_any_element(),
                    Some(Err(e)) => div().text_xs().text_color(color::danger()).child(e).into_any_element(),
                    None => div()
                        .text_xs()
                        .text_color(color::text_muted())
                        .child("Run the analysis to see its result here.")
                        .into_any_element(),
                };
                (a.title(), res)
            }
            RightTab::Plot => {
                let v = view.as_ref()?;
                (v.title(), self.plot_settings.clone().into_any_element())
            }
            RightTab::Report => {
                let vm = &self.wb.read(cx).vm;
                let a = vm.selected_analysis().cloned()?;
                let y = a.inputs.get("value").or_else(|| a.inputs.get("y")).cloned().unwrap_or_else(|| "value".into());
                let by = a.inputs.get("by").or_else(|| a.inputs.get("x")).filter(|s| !s.is_empty()).cloned();
                let headline = match vm.analysis_result(a.id) {
                    Some(Ok(e)) => e.headline.clone(),
                    _ => "(run the test first)".into(),
                };
                let name = vm.active_table.as_ref().map(|t| t.name.clone()).unwrap_or_default();
                let report = build_paper_report(&name, &a.op, &headline, &y, by.as_deref());
                (
                    op_title(&a.op),
                    v_flex()
                        .gap(px(theme::MD))
                        .child(self.copy_block("text", "RESULTS TEXT", report.results_text, false, cx))
                        .child(self.copy_block("py", "PYTHON", report.python_code, true, cx))
                        .child(self.copy_block("cli", "COMMAND LINE", report.cli_command, true, cx))
                        .into_any_element(),
                )
            }
            RightTab::Explain => {
                let op = self.wb.read(cx).vm.selected_analysis().map(|a| a.op.clone())?;
                let doc = self.wb.read(cx).vm.op_explainer(&op).to_string();
                if self.explain.as_ref().is_none_or(|(o, _)| *o != op) {
                    let tv = cx.new(|cx| TextView::new(doc, cx));
                    self.explain = Some((op.clone(), tv));
                }
                (
                    op_title(&op),
                    self.explain
                        .as_ref()
                        .map(|(_, tv)| tv.clone().into_any_element())
                        .unwrap_or_else(|| div().into_any_element()),
                )
            }
            RightTab::Session => {
                let vm = &self.wb.read(cx).vm;
                (
                    format!("{} runs", vm.analyses.len()),
                    v_flex()
                        .gap(px(theme::SM))
                        .children(vm.analyses.iter().map(|e| {
                            v_flex()
                                .gap(px(2.0))
                                .p(px(theme::SM))
                                .bg(color::raised())
                                .border_1()
                                .border_color(color::border())
                                .rounded(px(theme::RADIUS))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(color::text())
                                        .truncate()
                                        .child(e.title.clone()),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_family(theme::fonts::MONO)
                                        .text_color(color::accent_mark())
                                        .child(e.headline.clone()),
                                )
                        }))
                        .child(
                            div().text_xs().text_color(color::text_muted()).child(
                                "Every run is kept in .garnish/runs with its inputs; the same run again is reused.",
                            ),
                        )
                        .into_any_element(),
                )
            }
        };
        let label = match tab {
            RightTab::Variables => "ANALYSIS · VARIABLES",
            RightTab::Results => "RESULTS",
            RightTab::Plot => "PLOT SETTINGS",
            RightTab::Report => "FOR THE PAPER",
            RightTab::Explain => "EXPLAIN",
            RightTab::Session => "THIS SESSION",
        };
        Some(
            v_flex()
                .w(px(332.0))
                .h_full()
                .flex_none()
                .min_h_0()
                .bg(color::panel())
                .border_1()
                .border_color(color::border())
                .rounded(px(theme::RADIUS_LG))
                .overflow_hidden()
                .child(
                    v_flex()
                        .px(px(14.0))
                        .py(px(10.0))
                        .border_b_1()
                        .border_color(color::border())
                        .child(caps(label))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::text())
                                .truncate()
                                .child(title),
                        ),
                )
                .child(div().id("st-right").flex_1().min_h_0().overflow_y_scroll().p(px(14.0)).child(body))
                .into_any_element(),
        )
    }
}
