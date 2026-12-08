//! Statistics workspace: analysis first.
//!
//! Split into focused submodules:
//! - `analysis_panel`: Left Material 3 Expressive inspector (Analysis, Test or model, Variables, Checks, Run).
//! - `right_panel`: Right contextual panels (Results, Plot Settings, For the paper, Explain, Session).

mod analysis_panel;
mod right_panel;

use std::collections::HashSet;

use garnish_app_viewmodels::operations::roles;
use garnish_app_viewmodels::session::ViewDoc;
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::{
    AnyElement, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::TextView;

use crate::{SharedVm, Workbench, WorkbenchEvent};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LeftTab {
    Analysis,
    Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RightTab {
    Variables,
    Plot,
    Results,
    Report,
    Explain,
    Session,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JsonTab {
    Session,
    Pipeline,
}

/// The Statistics workspace.
pub struct StatisticsWorkspace {
    pub(super) wb: SharedVm,
    left: Option<LeftTab>,
    pub(super) right: Option<RightTab>,
    dock: Entity<crate::app::studio_dock::StudioDock>,
    pub(super) plot_settings: Entity<crate::ui::plot::settings::PlotSettingsPanel>,
    json_open: bool,
    json_tab: JsonTab,
    /// The explainer shown, and the op it was made for.
    pub(super) explain: Option<(String, Entity<TextView>)>,
    /// The block last copied (its "Copied" mark).
    pub(super) copied: Option<&'static str>,
    /// The op groups shown open (every group is freely collapsible, including the first).
    pub(super) open_groups: HashSet<&'static str>,
    /// Collapsible state of the "Checked on this data" diagnostics card.
    pub(super) checks_open: bool,
    _sub: Subscription,
}

impl StatisticsWorkspace {
    pub fn new(wb: SharedVm, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let dock = cx.new(|cx| {
            crate::app::studio_dock::StudioDock::new(
                "garnish-stats-dock",
                wb.clone(),
                crate::app::studio_dock::Scope::Analysis,
                None,
                window,
                cx,
            )
        });
        let plot_settings = cx.new(|cx| crate::ui::plot::settings::PlotSettingsPanel::new(wb.clone(), cx));
        // Seed open_groups once with the selected analysis's group so it starts open AND can be collapsed.
        let mut open_groups = HashSet::new();
        if let Some(op) = wb.read(cx).vm.selected_analysis().map(|a| a.op.clone()) {
            for (group, ops) in roles::groups() {
                if ops.contains(&op.as_str()) {
                    open_groups.insert(group);
                    break;
                }
            }
        }
        let sub = cx.observe(&wb, |this, _, cx| {
            Workbench::refresh_views(&this.wb, cx);
            cx.notify();
        });
        Workbench::refresh_views(&wb, cx);
        Self {
            wb,
            left: Some(LeftTab::Analysis),
            right: Some(RightTab::Variables),
            dock,
            plot_settings,
            json_open: false,
            json_tab: JsonTab::Session,
            explain: None,
            copied: None,
            open_groups,
            checks_open: true,
            _sub: sub,
        }
    }
}

pub(super) fn caps(label: &'static str) -> gpui::Div {
    div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text_muted()).child(label)
}

/// A selectable quiet neutral pill.
pub(super) fn pill(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(theme::RADIUS_SM))
        .border_1()
        .border_color(if active { color::accent() } else { color::border() })
        .bg(if active { color::selection() } else { color::canvas() })
        .text_xs()
        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .text_color(if active { color::accent_mark() } else { color::text_muted() })
        .cursor_pointer()
        .hover(|d| d.bg(color::hover()))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label.into())
}

/// A rail button using Kitchen's floating rounded icon-rail styling.
fn rail(
    id: &'static str,
    icon: IconName,
    tip: &'static str,
    active: bool,
    on_click: impl Fn(&mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    crate::ui::kitchen_rail_btn(id, icon, tip, active, on_click)
}

/// A label over its control (inputs: their names are long).
pub(super) fn stacked(label: impl Into<SharedString>, control: AnyElement) -> gpui::Div {
    v_flex()
        .w_full()
        .gap(px(3.0))
        .child(div().text_xs().text_color(color::text_muted()).truncate().child(label.into()))
        .child(control)
}

/// A row: a label and its control.
pub(super) fn field(label: &'static str, control: AnyElement) -> gpui::Div {
    h_flex()
        .w_full()
        .gap(px(theme::SM))
        .items_center()
        .child(div().flex_none().w(px(64.0)).truncate().text_xs().text_color(color::text_muted()).child(label))
        .child(div().flex_1().min_w_0().child(control))
}

impl Render for StatisticsWorkspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (has_table, selected) = {
            let vm = &self.wb.read(cx).vm;
            let plots: Vec<ViewDoc> = vm
                .selected_analysis()
                .map(|a| vm.analysis_plots(a.id).into_iter().cloned().collect())
                .unwrap_or_default();
            let sel = plots.iter().find(|v| v.id == vm.selected_view_id).or_else(|| plots.first()).cloned();
            (vm.active_table.is_some(), sel)
        };
        if !has_table {
            let wb = self.wb.clone();
            return div()
                .size_full()
                .p(px(theme::PANE_GAP))
                .child(
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .gap(px(theme::MD))
                        .bg(color::panel())
                        .rounded(px(theme::RADIUS_LG))
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::text())
                                .child("No table open"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(color::text_muted())
                                .child("Open a table, or start from an example, to plot and test it."),
                        )
                        .child(
                            Button::new("st-open")
                                .primary()
                                .small()
                                .label("Open a table…")
                                .on_click(move |_, _, cx| wb.update(cx, |_, cx| cx.emit(WorkbenchEvent::OpenPicker))),
                        ),
                )
                .into_any_element();
        }

        // ---- Floating Kitchen Rails (no duplicate second top bar!) ----
        let dock_add = self.dock.clone();
        let me_json = cx.entity().downgrade();
        let tab_button =
            |id: &'static str, icon: IconName, tip: &'static str, tab: LeftTab, this: &Self, cx: &mut Context<Self>| {
                let me = cx.entity().downgrade();
                rail(id, icon, tip, this.left == Some(tab), move |_, cx| {
                    let _ = me.update(cx, |this, cx| {
                        this.left = if this.left == Some(tab) { None } else { Some(tab) };
                        cx.notify();
                    });
                })
            };
        let left_rail = crate::ui::kitchen_rail()
            .child(tab_button(
                "st-l-analysis",
                IconName::SlidersHorizontal,
                "Tests & diagnostics",
                LeftTab::Analysis,
                self,
                cx,
            ))
            .child(tab_button("st-l-src", IconName::Table, "The table's columns", LeftTab::Source, self, cx))
            .child(div().w(px(22.0)).h(px(1.0)).my(px(2.0)).bg(color::border()))
            .child(rail(
                "st-add-plot-rail",
                IconName::Plus,
                "Add plot or arrange views…",
                false,
                move |window, cx| {
                    dock_add.update(cx, |d, cx| d.open_dialog(window, cx));
                },
            ));
        let right_button = |id: &'static str,
                            icon: IconName,
                            tip: &'static str,
                            tab: RightTab,
                            this: &Self,
                            cx: &mut Context<Self>| {
            let me = cx.entity().downgrade();
            rail(id, icon, tip, this.right == Some(tab), move |_, cx| {
                let _ = me.update(cx, |this, cx| {
                    this.right = if this.right == Some(tab) { None } else { Some(tab) };
                    cx.notify();
                });
            })
        };
        let right_rail = crate::ui::kitchen_rail()
            .child(right_button(
                "st-r-vars",
                IconName::SlidersHorizontal,
                "Analysis variables & options",
                RightTab::Variables,
                self,
                cx,
            ))
            .child(right_button("st-r-plot", IconName::Palette, "View settings & palette", RightTab::Plot, self, cx))
            .child(div().w(px(22.0)).h(px(1.0)).my(px(2.0)).bg(color::border()))
            .child(right_button("st-r-res", IconName::FileText, "Results", RightTab::Results, self, cx))
            .child(right_button("st-r-rep", IconName::CodeXml, "For the paper", RightTab::Report, self, cx))
            .child(right_button("st-r-exp", IconName::Info, "Explain the test", RightTab::Explain, self, cx))
            .child(right_button("st-r-ses", IconName::Clock, "This session's runs", RightTab::Session, self, cx))
            .child(div().flex_1())
            .child(rail(
                "st-json-rail",
                IconName::CodeXml,
                "Toggle Session & pipeline JSON",
                self.json_open,
                move |_, cx| {
                    let _ = me_json.update(cx, |this, cx| {
                        this.json_open = !this.json_open;
                        cx.notify();
                    });
                },
            ));

        let left = match (self.left, selected.as_ref()) {
            (Some(LeftTab::Analysis), plot) => Some(self.analysis_panel(plot, cx)),
            (Some(LeftTab::Source), _) => {
                let vm = &self.wb.read(cx).vm;
                let loaded = vm.active_table.as_ref().expect("table");
                Some(
                    v_flex()
                        .w(px(248.0))
                        .h_full()
                        .flex_none()
                        .gap(px(theme::SM))
                        .p(px(theme::MD))
                        .bg(color::panel())
                        .border_1()
                        .border_color(color::border())
                        .rounded(px(theme::RADIUS_LG))
                        .child(caps("TABLE"))
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::text())
                                .truncate()
                                .child(loaded.name.clone()),
                        )
                        .child(div().text_xs().text_color(color::text_muted()).child(format!(
                            "{} rows · {} columns",
                            loaded.preview.total_rows,
                            loaded.columns.len()
                        )))
                        .children(loaded.columns.iter().map(|c| {
                            h_flex()
                                .gap(px(theme::SM))
                                .px(px(theme::SM))
                                .py(px(4.0))
                                .bg(color::raised())
                                .rounded(px(theme::RADIUS_SM))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_xs()
                                        .font_family(theme::fonts::MONO)
                                        .text_color(color::text())
                                        .child(c.name.clone()),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .text_xs()
                                        .text_color(color::text_muted())
                                        .child(garnish_app_viewmodels::role_label(c.role)),
                                )
                        }))
                        .into_any_element(),
                )
            }
            _ => None,
        };

        let center = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .bg(color::panel())
            .border_1()
            .border_color(color::border())
            .rounded(px(theme::RADIUS_LG))
            .overflow_hidden()
            .child(self.dock.clone());
        let right = self.right_panel(selected.as_ref(), cx);

        let json = self.json_open.then(|| {
            let vm = &self.wb.read(cx).vm;
            let text = match self.json_tab {
                JsonTab::Session => vm.session_doc().to_json(),
                JsonTab::Pipeline => vm.session_doc().compile_pipeline().to_json(),
            };
            let (m1, m2, mc) = (cx.entity().downgrade(), cx.entity().downgrade(), cx.entity().downgrade());
            v_flex()
                .h(px(200.0))
                .flex_none()
                .bg(color::raised())
                .border_t_1()
                .border_color(color::border())
                .child(
                    h_flex()
                        .px(px(theme::MD))
                        .py(px(4.0))
                        .gap(px(theme::XS))
                        .items_center()
                        .border_b_1()
                        .border_color(color::border())
                        .child(pill("st-j-ses", "session.json", self.json_tab == JsonTab::Session, move |_, cx| {
                            let _ = m1.update(cx, |t, cx| {
                                t.json_tab = JsonTab::Session;
                                cx.notify();
                            });
                        }))
                        .child(pill("st-j-pipe", "pipeline.json", self.json_tab == JsonTab::Pipeline, move |_, cx| {
                            let _ = m2.update(cx, |t, cx| {
                                t.json_tab = JsonTab::Pipeline;
                                cx.notify();
                            });
                        }))
                        .child(div().flex_1())
                        .child(
                            Button::new("st-j-close")
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::Close))
                                .tooltip("Hide")
                                .on_click(move |_, _, cx| {
                                    let _ = mc.update(cx, |t, cx| {
                                        t.json_open = false;
                                        cx.notify();
                                    });
                                }),
                        ),
                )
                .child(
                    div()
                        .id("st-json")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p(px(theme::SM))
                        .text_xs()
                        .font_family(theme::fonts::MONO)
                        .text_color(color::text())
                        .child(text),
                )
        });

        v_flex()
            .size_full()
            .bg(color::chrome())
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .p(px(theme::PANE_GAP))
                    .gap(px(theme::PANE_GAP))
                    .child(left_rail)
                    .children(left)
                    .child(center)
                    .children(right)
                    .child(right_rail),
            )
            .children(json)
            .into_any_element()
    }
}
