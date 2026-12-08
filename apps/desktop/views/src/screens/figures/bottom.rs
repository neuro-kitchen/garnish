//! The panel under the artboard: the shown figure's summary, its result table, its text and code.

use lienzo::ThemeName;
use garnish_app_viewmodels::AnalysisEntry;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Sizable as _, h_flex, v_flex};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use kitchen_ui::theme::{self, color};

use super::FiguresScreen;
use super::controls::{FigBottomTab, chip};

/// The figure shown, in words: its result and the columns it compares.
pub(super) struct Shown {
    pub headline: String,
    pub table_name: String,
    pub y_col: String,
    pub grp_col: Option<String>,
    pub test_id: String,
    pub latest: Option<AnalysisEntry>,
}

impl FiguresScreen {
    pub(super) fn bottom_panel(&self, shown: Shown, style: ThemeName, cx: &mut Context<Self>) -> AnyElement {
        let Shown { headline, table_name, y_col, grp_col, test_id, latest } = shown;
        if self.bottom_open {
            let me_t1 = cx.entity().downgrade();
            let me_t2 = cx.entity().downgrade();
            let me_t3 = cx.entity().downgrade();
            let me_hide = cx.entity().downgrade();
            let body = match self.bottom_tab {
                FigBottomTab::Summary => v_flex()
                    .gap(px(theme::XS))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::text())
                            .child(headline.clone()),
                    )
                    .child(div().text_xs().text_color(color::text_muted()).child(format!(
                        "Source: {table_name} · {} · {:?}",
                        self.width.mm(),
                        style
                    )))
                    .into_any_element(),
                FigBottomTab::Results => match latest.as_ref().and_then(|e| e.grid.as_ref()) {
                    Some(grid) => crate::render_table_grid("fig-bottom-grid", grid).into_any_element(),
                    None => {
                        div().text_xs().text_color(color::text_muted()).child("No result table yet.").into_any_element()
                    }
                },
                FigBottomTab::Paper => {
                    let report = garnish_app_viewmodels::session::build_paper_report(
                        &table_name,
                        &test_id,
                        &headline,
                        &y_col,
                        grp_col.as_deref(),
                    );
                    v_flex()
                        .gap(px(theme::SM))
                        .child(div().text_xs().text_color(color::text()).child(report.results_text))
                        .child(
                            div()
                                .p(px(theme::SM))
                                .bg(color::raised())
                                .border_1()
                                .border_color(color::border())
                                .rounded(px(theme::RADIUS_SM))
                                .text_xs()
                                .font_family(theme::fonts::MONO)
                                .text_color(color::text_muted())
                                .child(report.cli_command),
                        )
                        .into_any_element()
                }
            };
            v_flex()
                .h(px(176.0))
                .flex_none()
                .bg(color::panel())
                .border_t_1()
                .border_color(color::border())
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .px(px(theme::MD))
                        .py(px(4.0))
                        .bg(color::raised())
                        .border_b_1()
                        .border_color(color::border())
                        .child(
                            h_flex()
                                .gap(px(theme::XS))
                                .child(chip(
                                    "fig-bt-sum",
                                    "Summary",
                                    self.bottom_tab == FigBottomTab::Summary,
                                    move |_, cx| {
                                        let _ = me_t1.update(cx, |this, cx| {
                                            this.bottom_tab = FigBottomTab::Summary;
                                            cx.notify();
                                        });
                                    },
                                ))
                                .child(chip(
                                    "fig-bt-res",
                                    "Results table",
                                    self.bottom_tab == FigBottomTab::Results,
                                    move |_, cx| {
                                        let _ = me_t2.update(cx, |this, cx| {
                                            this.bottom_tab = FigBottomTab::Results;
                                            cx.notify();
                                        });
                                    },
                                ))
                                .child(chip(
                                    "fig-bt-pap",
                                    "For the paper & Code",
                                    self.bottom_tab == FigBottomTab::Paper,
                                    move |_, cx| {
                                        let _ = me_t3.update(cx, |this, cx| {
                                            this.bottom_tab = FigBottomTab::Paper;
                                            cx.notify();
                                        });
                                    },
                                )),
                        )
                        .child(Button::new("fig-bt-hide").ghost().xsmall().label("Hide").on_click(move |_, _, cx| {
                            let _ = me_hide.update(cx, |this, cx| {
                                this.bottom_open = false;
                                cx.notify();
                            });
                        })),
                )
                .child(div().id("fig-bt-scroll").flex_1().min_h_0().overflow_y_scroll().p(px(theme::MD)).child(body))
                .into_any_element()
        } else {
            let me_show = cx.entity().downgrade();
            h_flex()
                .flex_none()
                .h(px(32.0))
                .justify_between()
                .items_center()
                .px(px(theme::MD))
                .bg(color::raised())
                .border_t_1()
                .border_color(color::border())
                .child(
                    div()
                        .text_xs()
                        .font_family(theme::fonts::MONO)
                        .text_color(color::text_muted())
                        .truncate()
                        .child(headline),
                )
                .child(Button::new("fig-bt-show").ghost().xsmall().label("Show details").on_click(move |_, _, cx| {
                    let _ = me_show.update(cx, |this, cx| {
                        this.bottom_open = true;
                        cx.notify();
                    });
                }))
                .into_any_element()
        }
    }
}
