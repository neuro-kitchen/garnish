//! Side pane listing workspace tables and opened files.

use gpui::{Context, FontWeight, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};
use kitchen_ui::theme::{self, color};

use crate::SharedVm;
use crate::ui::{pane, section_label};

/// Side pane listing workspace tables and opened files (folds into the Panels drawer when narrow).
pub struct TablesSidePane {
    vm: SharedVm,
}

impl TablesSidePane {
    pub fn new(vm: SharedVm, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |_, _, cx| cx.notify()).detach();
        Self { vm }
    }

    fn render_list(&self, cx: &Context<Self>) -> gpui::Div {
        let vm = &self.vm.read(cx).vm;
        let mut p = pane("Tables").child(
            div()
                .text_xs()
                .text_color(color::text_muted())
                .truncate()
                .child(format!("Workspace: {}", vm.workspace.display())),
        );

        if let Some(active) = &vm.active_table {
            p = p.child(section_label("ACTIVE TABLE")).child(
                div()
                    .px(px(theme::SM))
                    .py(px(theme::XS))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::accent_mark())
                    .rounded(px(theme::RADIUS_SM))
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color::text())
                    .child(active.name.clone()),
            );
        }

        if !vm.opened_paths.is_empty() {
            p = p.child(section_label("OPENED FILES"));
            for path in &vm.opened_paths {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                p = p.child(
                    div()
                        .px(px(theme::SM))
                        .py(px(theme::XS))
                        .bg(color::raised())
                        .border_1()
                        .border_color(color::border())
                        .rounded(px(theme::RADIUS_SM))
                        .text_sm()
                        .text_color(color::text())
                        .child(name),
                );
            }
        }
        p
    }
}

impl Render for TablesSidePane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_list(cx)
    }
}
