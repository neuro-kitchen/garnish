//! Analyses workspace: full session log of every completed statistical analysis and run.

use gpui::component::{h_flex, v_flex};
use gpui::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use kitchen_ui::theme::{self, color};

use crate::ui::{muted, pane};
use crate::SharedVm;

/// Analyses workspace: full session log of every completed statistical analysis and run.
pub struct AnalysesScreen {
    vm: SharedVm,
}

impl AnalysesScreen {
    pub fn new(vm: SharedVm, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |_, _, cx| cx.notify()).detach();
        Self { vm }
    }
}

impl Render for AnalysesScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vm = &self.vm.read(cx).vm;
        let mut content = v_flex().id("analyses-scroll").size_full().gap(px(theme::MD)).overflow_y_scroll();

        if vm.analyses.is_empty() {
            content = content.child(
                div()
                    .p(px(theme::LG))
                    .bg(color::canvas())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS_LG))
                    .child(muted("No analyses recorded yet. Open a table and run a test in Statistics or Pipeline.")),
            );
        } else {
            for entry in &vm.analyses {
                content = content.child(
                    v_flex()
                        .gap(px(theme::XS))
                        .p(px(theme::MD))
                        .bg(color::raised())
                        .border_1()
                        .border_color(color::border())
                        .rounded(px(theme::RADIUS))
                        .child(
                            h_flex()
                                .justify_between()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(color::text())
                                        .child(entry.title.clone()),
                                )
                                .child(div().text_xs().text_color(color::text_muted()).child(entry.table_name.clone())),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::fonts::MONO)
                                .text_color(color::accent_mark())
                                .child(entry.headline.clone()),
                        ),
                );
            }
        }

        v_flex().size_full().gap(px(theme::PANE_GAP)).p(px(theme::PANE_GAP)).child(
            pane("Analyses")
                .flex_1()
                .min_h_0()
                .child(muted(format!("{} recorded analyses in this session.", vm.analyses.len())))
                .child(div().flex_1().min_h_0().overflow_hidden().child(content)),
        )
    }
}
