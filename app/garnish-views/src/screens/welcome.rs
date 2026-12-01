//! VS Code-style Welcome overlay (reopened anytime from `Help → Welcome` or `Ctrl+K`).

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Sizable as _, h_flex, v_flex};
use gpui::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use kitchen_shell::frame::fit;
use kitchen_ui::theme::{self, color};

use crate::ui::{muted, section_label, status_dot};
use crate::{SharedVm, Workbench, WorkbenchEvent, plot_canvas};

/// VS Code-style Welcome overlay (shown on launch without taking a tab in the title-bar switcher;
/// reopened anytime from `Help → Welcome` or `Ctrl+K`).
pub struct WelcomeOverlay {
    vm: SharedVm,
}

impl WelcomeOverlay {
    pub fn new(vm: SharedVm, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |_, _, cx| cx.notify()).detach();
        Self { vm }
    }
}

impl Render for WelcomeOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fit(window);
        let vm_ref = &self.vm.read(cx).vm;

        let header = h_flex()
            .justify_between()
            .items_start()
            .child(
                v_flex()
                    .gap(px(theme::XS))
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::text())
                            .child("Welcome to garnish"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::fonts::MONO)
                            .text_color(color::text_muted())
                            .child(".csv · .tsv · .parquet · .ipc · .arrow · .feather · .json · .ndjson · .zarr"),
                    ),
            )
            .child(Button::new("welcome-close").ghost().xsmall().label("× Close").on_click({
                let wb = self.vm.clone();
                move |_, _, cx| wb.update(cx, |_, cx| cx.emit(WorkbenchEvent::DismissWelcome))
            }));

        let wb_open = self.vm.clone();
        let drop_zone = v_flex()
            .gap(px(theme::SM))
            .p(px(theme::LG))
            .bg(color::raised())
            .border_1()
            .border_color(color::border())
            .rounded(px(theme::RADIUS_LG))
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color::text())
                    .child("Open a table"),
            )
            .child(muted(
                "Columns get their roles (measure, group, id) from a .columns.json sidecar if present; otherwise adjust them in Data.",
            ))
            .child(
                h_flex()
                    .gap(px(theme::SM))
                    .pt(px(theme::XS))
                    .child(
                        Button::new("welcome-open-file")
                            .primary()
                            .xsmall()
                            .label("Open file…")
                            .on_click(move |_, _, cx| wb_open.update(cx, |_, cx| cx.emit(WorkbenchEvent::OpenPicker))),
                    ),
            )
            .children(vm_ref.error.clone().map(|err| {
                div()
                    .px(px(theme::SM))
                    .py(px(theme::XS))
                    .bg(color::control())
                    .border_1()
                    .border_color(color::danger())
                    .rounded(px(theme::RADIUS_SM))
                    .text_xs()
                    .text_color(color::danger())
                    .child(err)
            }));

        let example_cards: Vec<_> = vm_ref
            .example_previews
            .iter()
            .enumerate()
            .map(|(idx, (kind, scene))| {
                let kind = *kind;
                let vm_click = self.vm.clone();
                v_flex()
                    .id(SharedString::from(format!("welcome-dataset-{idx}")))
                    .flex_1()
                    .min_w(px(170.0))
                    .gap(px(theme::XS))
                    .p(px(theme::SM))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::border())
                    .hover(|d| d.border_color(color::accent_mark()))
                    .rounded(px(theme::RADIUS_LG))
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _window, cx| {
                        vm_click.update(cx, |w, cx| {
                            w.vm.load_example(kind);
                            cx.emit(WorkbenchEvent::TableOpened);
                            cx.notify();
                        });
                    }))
                    .child(div().h(px(96.0)).w_full().child(plot_canvas::mini_canvas(scene)))
                    .child(
                        div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(kind.title()),
                    )
                    .child(div().text_xs().text_color(color::text_muted()).child(kind.subtitle()))
            })
            .collect();

        let examples_section = v_flex()
            .gap(px(theme::SM))
            .child(
                h_flex().gap(px(theme::SM)).items_center().child(section_label("BENCHMARK DATASETS")).child(
                    div()
                        .text_xs()
                        .text_color(color::text_muted())
                        .child("Classic scientific datasets bundled locally; click to open in Data."),
                ),
            )
            .child(if f.folded() {
                v_flex().gap(px(theme::SM)).children(example_cards)
            } else {
                h_flex().gap(px(theme::SM)).children(example_cards)
            });

        let recent_body: Vec<gpui::AnyElement> = if vm_ref.opened_paths.is_empty() {
            vec![
                div()
                    .px(px(theme::MD))
                    .py(px(theme::SM))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS))
                    .text_xs()
                    .text_color(color::text_muted())
                    .child("No recent files yet. Click Open file… or choose a benchmark dataset above.")
                    .into_any_element(),
            ]
        } else {
            vm_ref
                .opened_paths
                .iter()
                .enumerate()
                .map(|(i, path)| {
                    let path_clone = path.clone();
                    let vm_open = self.vm.clone();
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    h_flex()
                        .id(SharedString::from(format!("recent-path-{i}")))
                        .justify_between()
                        .gap(px(theme::SM))
                        .px(px(theme::MD))
                        .py(px(theme::SM))
                        .bg(color::raised())
                        .border_1()
                        .border_color(color::border())
                        .hover(|d| d.border_color(color::accent_mark()))
                        .rounded(px(theme::RADIUS))
                        .cursor_pointer()
                        .on_click(cx.listener(move |_, _, _window, cx| {
                            Workbench::open(&vm_open, path_clone.clone(), cx);
                        }))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(color::text())
                                        .truncate()
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(color::text_muted())
                                        .truncate()
                                        .child(path.display().to_string()),
                                ),
                        )
                        .child(div().flex_none().text_xs().text_color(color::text_muted()).child("open"))
                        .into_any_element()
                })
                .collect()
        };

        let main_col = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(color::panel())
            .rounded(px(theme::RADIUS_LG))
            .overflow_hidden()
            .child(
                v_flex()
                    .id("welcome-main-col")
                    .size_full()
                    .gap(px(theme::LG))
                    .p(px(theme::LG))
                    .overflow_y_scroll()
                    .child(header)
                    .child(drop_zone)
                    .child(examples_section)
                    .child(v_flex().gap(px(theme::XS)).child(section_label("RECENT")).children(recent_body)),
            );

        let check_row = |title: String, detail: String, ok: bool| {
            h_flex()
                .gap(px(theme::SM))
                .items_start()
                .w_full()
                .child(div().pt(px(5.0)).flex_none().child(status_dot(if ok {
                    color::success()
                } else {
                    color::warning()
                })))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(title))
                        .child(div().text_xs().text_color(color::text_muted()).child(detail)),
                )
        };

        let ws_short = vm_ref
            .workspace
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| vm_ref.workspace.display().to_string());

        let sys_card = v_flex()
            .gap(px(theme::SM))
            .p(px(theme::LG))
            .bg(color::panel())
            .rounded(px(theme::RADIUS_LG))
            .child(section_label("THIS COMPUTER"))
            .child(check_row(
                format!("Drawing: {}", vm_ref.system.drawing),
                "GPU-composited vector canvas and UI".into(),
                true,
            ))
            .child(check_row(
                format!("Threads: {} available", vm_ref.system.threads),
                "Parallel table, statistics, and layout".into(),
                vm_ref.system.threads > 1,
            ))
            .child(check_row(
                format!("Compute: {}", vm_ref.system.compute),
                "Selected via GARNISH_BACKEND (CUDA, wgpu, or CPU)".into(),
                true,
            ))
            .child(check_row(
                format!("Operations: {} registered", vm_ref.ops.len()),
                format!("Workspace: {ws_short}"),
                !vm_ref.ops.is_empty(),
            ));

        let privacy_card = v_flex()
            .gap(px(theme::XS))
            .p(px(theme::LG))
            .bg(color::panel())
            .rounded(px(theme::RADIUS_LG))
            .child(section_label("YOUR FILES"))
            .child(muted(
                "Opened files stay on this computer. Only the parts on screen are read; nothing is uploaded unless you connect to a server.",
            ));

        let right_col = (!f.drawer())
            .then(|| v_flex().w(px(300.0)).flex_none().gap(px(theme::PANE_GAP)).child(sys_card).child(privacy_card));

        let layout = if f.folded() {
            v_flex().size_full().gap(px(theme::PANE_GAP)).p(px(theme::PANE_GAP))
        } else {
            h_flex().size_full().gap(px(theme::PANE_GAP)).p(px(theme::PANE_GAP))
        };
        div().size_full().bg(color::chrome()).child(layout.child(main_col).children(right_col))
    }
}
