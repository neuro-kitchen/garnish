//! Statistics workspace: idiomatic `gpui-kit` / `kitchen-ui` layout matching `lucem` & `dsp-kitchen`
//! (`items_stretch()` full-height columns, `MenuSelect` dropdowns, Paprika accent/selection tokens,
//! symmetric left/right icon rails, live `plot_canvas` cards, and collapsible `{ } Session & pipeline`).

use garnish_viewmodels::StatOp;
use garnish_viewmodels::session::{StatPlotKind, build_paper_report};
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::{
    Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use kitchen_shell::container::Arrangement;
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::MenuSelect;

use crate::{SharedVm, Workbench, WorkbenchEvent, plot_canvas, render_table_grid};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LeftTab {
    View,
    Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RightTab {
    Results,
    Report,
    Explain,
    Session,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JsonDrawerTab {
    Session,
    Pipeline,
}

/// Interactive Statistics workspace.
pub struct StatisticsWorkspace {
    wb: SharedVm,
    left: Option<LeftTab>,
    right: Option<RightTab>,
    arrangement: Arrangement,
    json_drawer: bool,
    json_tab: JsonDrawerTab,
    _sub: Subscription,
}

impl StatisticsWorkspace {
    pub fn new(wb: SharedVm, cx: &mut Context<Self>) -> Self {
        let sub = cx.observe(&wb, |_, _, cx| cx.notify());
        Self {
            wb,
            left: Some(LeftTab::View),
            right: Some(RightTab::Results),
            arrangement: Arrangement::Vertical,
            json_drawer: false,
            json_tab: JsonDrawerTab::Session,
            _sub: sub,
        }
    }
}

fn sec_hdr(label: &'static str) -> gpui::Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color::text_muted())
        .child(label)
}

/// Paprika-themed selectable pill (never solid white on dark theme).
fn chip(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    let id_s: SharedString = id.into();
    div()
        .id(id_s)
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(theme::RADIUS_SM))
        .border_1()
        .border_color(if active { color::accent_mark() } else { color::border() })
        .bg(if active { color::selection() } else { color::control() })
        .text_xs()
        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .text_color(color::text())
        .cursor_pointer()
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label.into())
}

/// Paprika-themed icon rail button.
fn rail_icon(
    id: &'static str,
    icon: IconName,
    active: bool,
    on_click: impl Fn(&mut Window, &mut gpui::App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w(px(28.0))
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(theme::RADIUS))
        .bg(if active { color::accent() } else { gpui::transparent_black() })
        .text_color(if active { color::on_accent() } else { color::text_muted() })
        .hover(|d| if active { d } else { d.bg(color::hover()).text_color(color::text()) })
        .cursor_pointer()
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(Icon::new(icon).small())
}

impl Render for StatisticsWorkspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.wb.read(cx).vm.active_table.is_some() && self.wb.read(cx).vm.session.views.is_empty() {
            self.wb.update(cx, |w, _| w.vm.ensure_session_views());
        }

        let wb_read = self.wb.read(cx);
        let vm = &wb_read.vm;
        let busy = wb_read.busy;

        if vm.active_table.is_none() {
            return v_flex()
                .size_full()
                .p(px(theme::PANE_GAP))
                .child(
                    v_flex()
                        .flex_1()
                        .gap(px(theme::SM))
                        .p(px(theme::LG))
                        .bg(color::panel())
                        .rounded(px(theme::RADIUS_LG))
                        .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child("Statistics"))
                        .child(div().text_sm().text_color(color::text_muted()).child(
                            "No table open yet. Open a table via File → Open… or choose a benchmark dataset on Welcome.",
                        )),
                )
                .into_any_element();
        }

        let loaded = vm.active_table.as_ref().expect("active table");
        let sel_idx = vm.selected_stat_view.min(vm.session.views.len().saturating_sub(1));
        let sel_view = vm.session.views.get(sel_idx).cloned();
        let active_pal = vm.active_palette().clone();
        let palettes = vm.palettes.clone();
        let checks = vm.current_data_checks();
        let providers = vm.available_providers();

        // ---- Top Statistics Menu Row ----
        let arr_chips = Arrangement::ALL.into_iter().enumerate().map(|(i, arr)| {
            let active = self.arrangement == arr;
            let me = cx.entity().downgrade();
            chip(format!("st-arr-{i}"), arr.title(), active, move |_, cx| {
                let _ = me.update(cx, |this, cx| {
                    this.arrangement = arr;
                    cx.notify();
                });
            })
        });

        let mut pal_names: Vec<SharedString> = palettes.iter().map(|p| SharedString::from(p.name.clone())).collect();
        pal_names.push("+ Create new…".into());
        let pal_sel = palettes.iter().position(|p| p.name == active_pal.name);
        let pal_list_clone = palettes.clone();
        let wb_pal = self.wb.clone();
        let pal_select = MenuSelect::new("st-pal-menu", pal_names, pal_sel, move |idx, _, cx| {
            if idx >= pal_list_clone.len() {
                wb_pal.update(cx, |_, cx| cx.emit(WorkbenchEvent::OpenPaletteCreator));
            } else if let Some(p) = pal_list_clone.get(idx) {
                let name = p.name.clone();
                wb_pal.update(cx, |w, cx| {
                    w.vm.select_palette(name.clone());
                    cx.notify();
                });
            }
        });

        let wb_add = self.wb.clone();
        let me_json = cx.entity().downgrade();
        let menu_row = h_flex()
            .flex_none()
            .h(px(36.0))
            .justify_between()
            .items_center()
            .gap(px(theme::SM))
            .px(px(theme::MD))
            .bg(color::panel())
            .border_b_1()
            .border_color(color::border())
            .child(
                h_flex()
                    .gap(px(theme::SM))
                    .items_center()
                    .child(sec_hdr("STATISTICS"))
                    .child(
                        Button::new("st-add-view")
                            .outline()
                            .xsmall()
                            .label("+ Add view")
                            .on_click(move |_, _, cx| {
                                wb_add.update(cx, |w, cx| {
                                    w.vm.add_stat_view(StatPlotKind::Violin);
                                    cx.notify();
                                });
                            }),
                    )
                    .child(h_flex().gap(px(4.0)).children(arr_chips))
                    .child(div().w(px(theme::SM)))
                    .child(sec_hdr("PALETTE"))
                    .child(pal_select),
            )
            .child(
                Button::new("st-json-toggle")
                    .outline()
                    .xsmall()
                    .label("{ } Session & pipeline")
                    .on_click(move |_, _, cx| {
                        let _ = me_json.update(cx, |this, cx| {
                            this.json_drawer = !this.json_drawer;
                            cx.notify();
                        });
                    }),
            );

        // ---- Left Icon Rail (full height!) ----
        let me_l1 = cx.entity().downgrade();
        let me_l2 = cx.entity().downgrade();
        let left_rail = v_flex()
            .w(px(40.0))
            .h_full()
            .flex_none()
            .items_center()
            .py(px(theme::SM))
            .gap(px(theme::XS))
            .bg(color::chrome())
            .border_r_1()
            .border_color(color::border())
            .child(rail_icon("st-l-view", IconName::SlidersHorizontal, self.left == Some(LeftTab::View), move |_, cx| {
                let _ = me_l1.update(cx, |this, cx| {
                    this.left = if this.left == Some(LeftTab::View) { None } else { Some(LeftTab::View) };
                    cx.notify();
                });
            }))
            .child(rail_icon("st-l-src", IconName::Table, self.left == Some(LeftTab::Source), move |_, cx| {
                let _ = me_l2.update(cx, |this, cx| {
                    this.left = if this.left == Some(LeftTab::Source) { None } else { Some(LeftTab::Source) };
                    cx.notify();
                });
            }));

        // ---- Left Panel (View Editor or Source Columns, full height!) ----
        let left_panel = match self.left {
            Some(LeftTab::View) => {
                let plot_chips = StatPlotKind::ALL.into_iter().enumerate().map(|(i, kind)| {
                    let active = sel_view.as_ref().is_some_and(|v| v.kind == kind);
                    let wb_k = self.wb.clone();
                    chip(format!("st-kind-{i}"), kind.label(), active, move |_, cx| {
                        wb_k.update(cx, |w, cx| {
                            if let Some(v) = w.vm.session.views.get_mut(sel_idx) {
                                v.kind = kind;
                                if kind == StatPlotKind::PcaMap && v.transforms.is_empty() {
                                    v.transforms = vec!["garnish:pca".into(), "garnish:kmeans".into()];
                                }
                            }
                            let pk = match kind {
                                StatPlotKind::Box => garnish_viewmodels::PlotKind::Boxplot,
                                StatPlotKind::Violin => garnish_viewmodels::PlotKind::Violin,
                                StatPlotKind::Bar => garnish_viewmodels::PlotKind::Bar,
                                _ => garnish_viewmodels::PlotKind::Points,
                            };
                            w.vm.set_plot_kind(pk);
                            cx.notify();
                        });
                    })
                });

                // Clean dropdowns via `MenuSelect` (just like `lucem`!)
                let num_cols: Vec<String> = loaded.columns.iter().filter(|c| c.is_numeric).map(|c| c.name.clone()).collect();
                let num_opts: Vec<SharedString> = num_cols.iter().cloned().map(SharedString::from).collect();
                let num_sel = vm.selected_value_col.as_deref().and_then(|s| num_cols.iter().position(|c| c == s));
                let wb_y = self.wb.clone();
                let num_cols_c = num_cols.clone();
                let y_select = MenuSelect::new("st-y-sel", num_opts, num_sel, move |i, _, cx| {
                    if let Some(col) = num_cols_c.get(i).cloned() {
                        wb_y.update(cx, |w, cx| {
                            w.vm.set_value_col(col.clone());
                            if let Some(v) = w.vm.session.views.get_mut(sel_idx) {
                                v.y = Some(col);
                            }
                            cx.notify();
                        });
                    }
                });

                let all_cols: Vec<String> = loaded.columns.iter().map(|c| c.name.clone()).collect();
                let grp_opts: Vec<SharedString> = all_cols.iter().cloned().map(SharedString::from).collect();
                let grp_sel = vm.selected_group_col.as_deref().and_then(|s| all_cols.iter().position(|c| c == s));
                let wb_g = self.wb.clone();
                let all_cols_c = all_cols.clone();
                let grp_select = MenuSelect::new("st-g-sel", grp_opts, grp_sel, move |i, _, cx| {
                    if let Some(col) = all_cols_c.get(i).cloned() {
                        wb_g.update(cx, |w, cx| {
                            w.vm.set_group_col(col.clone());
                            if let Some(v) = w.vm.session.views.get_mut(sel_idx) {
                                v.groups = Some(col);
                            }
                            cx.notify();
                        });
                    }
                });

                let test_opts: Vec<SharedString> = StatOp::ALL.into_iter().map(|o| SharedString::from(o.label())).collect();
                let test_sel = sel_view
                    .as_ref()
                    .and_then(|v| StatOp::ALL.iter().position(|o| o.op_id() == v.test_id))
                    .or(Some(0));
                let wb_test = self.wb.clone();
                let test_select = MenuSelect::new("st-test-sel", test_opts, test_sel, move |i, _, cx| {
                    let op = StatOp::ALL[i];
                    wb_test.update(cx, |w, _| {
                        if let Some(v) = w.vm.session.views.get_mut(sel_idx) {
                            v.test_id = op.op_id().to_string();
                        }
                    });
                    Workbench::run(&wb_test, vec![op], false, cx);
                });

                let prov_opts: Vec<SharedString> = providers.iter().cloned().map(SharedString::from).collect();
                let prov_sel = sel_view.as_ref().and_then(|v| providers.iter().position(|p| p == &v.provider)).or(Some(0));
                let prov_c = providers.clone();
                let wb_pr = self.wb.clone();
                let prov_select = MenuSelect::new("st-prov-sel", prov_opts, prov_sel, move |i, _, cx| {
                    if let Some(p) = prov_c.get(i).cloned() {
                        wb_pr.update(cx, |w, cx| {
                            if let Some(v) = w.vm.session.views.get_mut(sel_idx) {
                                v.provider = p;
                            }
                            cx.notify();
                        });
                    }
                });

                let show_ci = sel_view.as_ref().is_some_and(|v| v.show_ci);
                let show_pts = sel_view.as_ref().is_none_or(|v| v.show_points);
                let active_op = test_sel.and_then(|i| StatOp::ALL.get(i).copied()).unwrap_or(StatOp::WelchAnova);
                let wb_run = self.wb.clone();
                let wb_ci = self.wb.clone();
                let wb_pts = self.wb.clone();
                let wb_fig = self.wb.clone();

                let field_row = |lbl: &'static str, ctrl: gpui::AnyElement| {
                    h_flex()
                        .justify_between()
                        .items_center()
                        .gap(px(theme::SM))
                        .child(div().w(px(56.0)).text_xs().text_color(color::text_muted()).child(lbl))
                        .child(div().flex_1().min_w_0().child(ctrl))
                };

                Some(
                    v_flex()
                        .w(px(268.0))
                        .h_full()
                        .flex_none()
                        .min_h_0()
                        .bg(color::panel())
                        .border_r_1()
                        .border_color(color::border())
                        .child(
                            div()
                                .id("st-left-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .p(px(theme::MD))
                                .child(
                                    v_flex()
                                        .gap(px(theme::LG))
                                        .child(
                                            v_flex()
                                                .gap(px(theme::XS))
                                                .child(sec_hdr("PLOT"))
                                                .child(h_flex().flex_wrap().gap(px(4.0)).children(plot_chips)),
                                        )
                                        .child(
                                            v_flex()
                                                .gap(px(theme::SM))
                                                .child(sec_hdr("MAPPING (AESTHETICS)"))
                                                .child(field_row("y", y_select.into_any_element()))
                                                .child(field_row("Groups", grp_select.into_any_element()))
                                                .child(
                                                    h_flex()
                                                        .justify_between()
                                                        .items_center()
                                                        .child(div().text_xs().text_color(color::text_muted()).child("Mean ± 95% CI"))
                                                        .child(Checkbox::new("st-chk-ci").checked(show_ci).on_click(move |_, _, cx| {
                                                            wb_ci.update(cx, |w, cx| {
                                                                if let Some(v) = w.vm.session.views.get_mut(sel_idx) {
                                                                    v.show_ci = !v.show_ci;
                                                                }
                                                                cx.notify();
                                                            });
                                                        })),
                                                )
                                                .child(
                                                    h_flex()
                                                        .justify_between()
                                                        .items_center()
                                                        .child(div().text_xs().text_color(color::text_muted()).child("Every point"))
                                                        .child(Checkbox::new("st-chk-pts").checked(show_pts).on_click(move |_, _, cx| {
                                                            wb_pts.update(cx, |w, cx| {
                                                                if let Some(v) = w.vm.session.views.get_mut(sel_idx) {
                                                                    v.show_points = !v.show_points;
                                                                }
                                                                cx.notify();
                                                            });
                                                        })),
                                                ),
                                        )
                                        .child(
                                            v_flex()
                                                .gap(px(theme::SM))
                                                .child(sec_hdr("STATISTICAL TEST"))
                                                .child(test_select)
                                                .child(field_row("Provider", prov_select.into_any_element()))
                                                .child(
                                                    Button::new("st-run-test-btn")
                                                        .outline()
                                                        .small()
                                                        .icon(Icon::new(IconName::Play).xsmall())
                                                        .label(format!("Run {}", active_op.label()))
                                                        .on_click(move |_, _, cx| {
                                                            Workbench::run(&wb_run, vec![active_op], false, cx);
                                                        }),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .id("st-make-fig-cta")
                                                .w_full()
                                                .py(px(7.0))
                                                .rounded(px(theme::RADIUS))
                                                .bg(color::accent())
                                                .text_color(color::on_accent())
                                                .text_xs()
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .gap(px(6.0))
                                                .cursor_pointer()
                                                .on_click(move |_, _, cx| {
                                                    wb_fig.update(cx, |w, cx| {
                                                        w.vm.add_generated_figure();
                                                        cx.emit(WorkbenchEvent::ShowFigures);
                                                        cx.notify();
                                                    });
                                                })
                                                .child(Icon::new(kitchen_ui::icons::standard::FILE_IMAGE).xsmall())
                                                .child("Make figure → Figures"),
                                        ),
                                ),
                        )
                        .into_any_element(),
                )
            }
            Some(LeftTab::Source) => Some(
                v_flex()
                    .w(px(240.0))
                    .h_full()
                    .flex_none()
                    .min_h_0()
                    .gap(px(theme::SM))
                    .p(px(theme::MD))
                    .bg(color::panel())
                    .border_r_1()
                    .border_color(color::border())
                    .child(sec_hdr("SOURCE TABLE"))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(loaded.name.clone()))
                    .child(div().text_xs().text_color(color::text_muted()).child(format!("{} rows · {} columns", loaded.preview.total_rows, loaded.columns.len())))
                    .children(loaded.columns.iter().map(|c| {
                        h_flex()
                            .justify_between()
                            .px(px(theme::SM))
                            .py(px(4.0))
                            .bg(color::raised())
                            .border_1()
                            .border_color(color::border())
                            .rounded(px(theme::RADIUS_SM))
                            .child(div().text_xs().font_family(theme::fonts::MONO).text_color(color::text()).child(c.name.clone()))
                            .child(div().text_xs().text_color(color::text_muted()).child(format!("{:?}", c.role)))
                    }))
                    .into_any_element(),
            ),
            None => None,
        };

        // ---- Center Dock Views (explicit concrete plot heights so canvas always draws!) ----
        let latest_headline = vm
            .analyses
            .first()
            .map(|a| a.headline.clone())
            .unwrap_or_else(|| "Pick a test in the left panel to compute results".into());

        let view_cards: Vec<_> = vm
            .session
            .views
            .iter()
            .enumerate()
            .map(|(i, vdoc)| {
                let selected = i == sel_idx;
                let wb_sel = self.wb.clone();
                let title = vdoc.title();
                let badge = if !vdoc.transforms.is_empty() {
                    vdoc.transforms.join(" → ")
                } else {
                    vdoc.test_id.clone()
                };
                let canvas_el = match &vm.active_scene {
                    Some(scene) => plot_canvas::scene_canvas(scene).into_any_element(),
                    None => div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .bg(color::canvas())
                        .text_sm()
                        .text_color(color::text_muted())
                        .child("Select a numeric column to render")
                        .into_any_element(),
                };
                v_flex()
                    .id(SharedString::from(format!("st-view-card-{}", vdoc.id)))
                    .w_full()
                    .min_w(px(300.0))
                    .bg(color::panel())
                    .border_1()
                    .border_color(if selected { color::accent_mark() } else { color::border() })
                    .rounded(px(theme::RADIUS_LG))
                    .overflow_hidden()
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        wb_sel.update(cx, |w, cx| {
                            w.vm.selected_stat_view = i;
                            cx.notify();
                        });
                    })
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .px(px(theme::MD))
                            .py(px(6.0))
                            .bg(color::raised())
                            .border_b_1()
                            .border_color(color::border())
                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(title))
                            .child(div().text_xs().font_family(theme::fonts::MONO).text_color(color::text_muted()).child(badge)),
                    )
                    // Explicit height guarantees GPUI canvas receives non-zero pixel bounds!
                    .child(div().w_full().h(px(260.0)).p(px(theme::XS)).child(canvas_el))
                    .child(
                        div()
                            .px(px(theme::MD))
                            .py(px(6.0))
                            .bg(color::raised())
                            .border_t_1()
                            .border_color(color::border())
                            .text_xs()
                            .font_family(theme::fonts::MONO)
                            .text_color(color::text())
                            .truncate()
                            .child(if busy { "Running through garnish-runtime…".into() } else { latest_headline.clone() }),
                    )
            })
            .collect();

        let center_dock = div()
            .id("st-center-dock")
            .flex_1()
            .h_full()
            .min_w_0()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(theme::SM))
            .child(v_flex().w_full().gap(px(theme::SM)).children(view_cards));

        // ---- Right Panel (full height!) ----
        let active_op_id = sel_view.as_ref().map(|v| v.test_id.as_str()).unwrap_or("garnish:welch_anova");
        let right_panel = match self.right {
            Some(RightTab::Results) => {
                let op_title = vm.analyses.first().map(|a| a.title.clone()).unwrap_or_else(|| active_op_id.to_string());
                let check_rows = checks.iter().map(|c| {
                    let dot = if c.pass { color::success() } else { color::warning() };
                    h_flex()
                        .gap(px(theme::SM))
                        .items_start()
                        .child(div().pt(px(5.0)).w(px(8.0)).h(px(8.0)).rounded_full().bg(dot).flex_none())
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(c.name.clone()))
                                .child(div().text_xs().font_family(theme::fonts::MONO).text_color(color::text()).child(c.value.clone()))
                                .child(div().text_xs().text_color(color::text_muted()).child(c.note.clone())),
                        )
                });
                let result_grid = vm
                    .analyses
                    .first()
                    .and_then(|e| e.grid.as_ref())
                    .map(|g| div().h(px(220.0)).child(render_table_grid("st-res-grid", g)).into_any_element());
                Some(
                    v_flex()
                        .w(px(360.0))
                        .h_full()
                        .flex_none()
                        .min_h_0()
                        .bg(color::panel())
                        .border_l_1()
                        .border_color(color::border())
                        .child(
                            v_flex()
                                .px(px(theme::MD))
                                .py(px(theme::SM))
                                .bg(color::raised())
                                .border_b_1()
                                .border_color(color::border())
                                .child(sec_hdr("OPERATION PERFORMED"))
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(op_title)),
                        )
                        .child(
                            div()
                                .id("st-right-res-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .p(px(theme::MD))
                                .child(
                                    v_flex()
                                        .gap(px(theme::MD))
                                        .child(
                                            v_flex()
                                                .gap(px(theme::SM))
                                                .p(px(theme::SM))
                                                .bg(color::raised())
                                                .border_1()
                                                .border_color(color::border())
                                                .rounded(px(theme::RADIUS))
                                                .child(sec_hdr("CHECKED ON THIS DATA"))
                                                .children(check_rows),
                                        )
                                        .child(
                                            v_flex()
                                                .gap(px(theme::XS))
                                                .child(sec_hdr("TEST & RESULTS"))
                                                .child(div().text_xs().font_family(theme::fonts::MONO).text_color(color::accent_mark()).child(latest_headline.clone())),
                                        )
                                        .children(result_grid),
                                ),
                        )
                        .into_any_element(),
                )
            }
            Some(RightTab::Report) => {
                let y = vm.selected_value_col.as_deref().unwrap_or("value");
                let report = build_paper_report(&loaded.name, active_op_id, &latest_headline, y, vm.selected_group_col.as_deref());
                Some(
                    v_flex()
                        .w(px(360.0))
                        .h_full()
                        .flex_none()
                        .min_h_0()
                        .bg(color::panel())
                        .border_l_1()
                        .border_color(color::border())
                        .child(
                            v_flex()
                                .px(px(theme::MD))
                                .py(px(theme::SM))
                                .bg(color::raised())
                                .border_b_1()
                                .border_color(color::border())
                                .child(sec_hdr("FOR THE PAPER & CODE"))
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(active_op_id.to_string())),
                        )
                        .child(
                            div()
                                .id("st-right-rep-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .p(px(theme::MD))
                                .child(
                                    v_flex()
                                        .gap(px(theme::MD))
                                        .child(v_flex().gap(px(theme::XS)).child(sec_hdr("RESULTS TEXT")).child(div().p(px(theme::SM)).bg(color::raised()).border_1().border_color(color::border()).rounded(px(theme::RADIUS)).text_xs().text_color(color::text()).child(report.results_text)))
                                        .child(v_flex().gap(px(theme::XS)).child(sec_hdr("PYTHON")).child(div().p(px(theme::SM)).bg(color::raised()).border_1().border_color(color::border()).rounded(px(theme::RADIUS)).text_xs().font_family(theme::fonts::MONO).text_color(color::text()).child(report.python_code)))
                                        .child(v_flex().gap(px(theme::XS)).child(sec_hdr("COMMAND LINE")).child(div().p(px(theme::SM)).bg(color::raised()).border_1().border_color(color::border()).rounded(px(theme::RADIUS)).text_xs().font_family(theme::fonts::MONO).text_color(color::text()).child(report.cli_command))),
                                ),
                        )
                        .into_any_element(),
                )
            }
            Some(RightTab::Explain) => {
                let doc = vm.op_explainer(active_op_id);
                Some(
                    v_flex()
                        .w(px(340.0))
                        .h_full()
                        .flex_none()
                        .min_h_0()
                        .bg(color::panel())
                        .border_l_1()
                        .border_color(color::border())
                        .child(
                            v_flex()
                                .px(px(theme::MD))
                                .py(px(theme::SM))
                                .bg(color::raised())
                                .border_b_1()
                                .border_color(color::border())
                                .child(sec_hdr("EXPLAIN"))
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(active_op_id.to_string())),
                        )
                        .child(
                            div()
                                .id("st-right-exp-scroll")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .p(px(theme::MD))
                                .text_xs()
                                .text_color(color::text())
                                .child(doc.to_string()),
                        )
                        .into_any_element(),
                )
            }
            Some(RightTab::Session) => Some(
                v_flex()
                    .w(px(300.0))
                    .h_full()
                    .flex_none()
                    .min_h_0()
                    .bg(color::panel())
                    .border_l_1()
                    .border_color(color::border())
                    .child(
                        h_flex()
                            .justify_between()
                            .px(px(theme::MD))
                            .py(px(theme::SM))
                            .bg(color::raised())
                            .border_b_1()
                            .border_color(color::border())
                            .child(sec_hdr("THIS SESSION"))
                            .child(div().text_xs().text_color(color::text_muted()).child(format!("{} runs", vm.analyses.len()))),
                    )
                    .child(
                        div()
                            .id("st-right-ses-scroll")
                            .flex_1()
                            .min_h_0()
                            .overflow_y_scroll()
                            .p(px(theme::MD))
                            .child(
                                v_flex()
                                    .gap(px(theme::SM))
                                    .children(vm.analyses.iter().map(|entry| {
                                        v_flex()
                                            .gap(px(2.0))
                                            .p(px(theme::SM))
                                            .bg(color::raised())
                                            .border_1()
                                            .border_color(color::border())
                                            .rounded(px(theme::RADIUS))
                                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(entry.title.clone()))
                                            .child(div().text_xs().font_family(theme::fonts::MONO).text_color(color::accent_mark()).child(entry.headline.clone()))
                                    }))
                                    .child(div().text_xs().text_color(color::text_muted()).child(
                                        "Every run is kept in .garnish/runs with its inputs; identical runs are reused.",
                                    )),
                            ),
                    )
                    .into_any_element(),
            ),
            None => None,
        };

        // ---- Right Icon Rail (full height! Results -> Report -> [spacer] -> Explain -> Session) ----
        let (me_r1, me_r2, me_r3, me_r4) = (
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
            cx.entity().downgrade(),
        );
        let right_rail = v_flex()
            .w(px(40.0))
            .h_full()
            .flex_none()
            .items_center()
            .py(px(theme::SM))
            .gap(px(theme::XS))
            .bg(color::chrome())
            .border_l_1()
            .border_color(color::border())
            .child(rail_icon("st-r-res", IconName::FileText, self.right == Some(RightTab::Results), move |_, cx| {
                let _ = me_r1.update(cx, |this, cx| {
                    this.right = if this.right == Some(RightTab::Results) { None } else { Some(RightTab::Results) };
                    cx.notify();
                });
            }))
            .child(rail_icon("st-r-rep", IconName::CodeXml, self.right == Some(RightTab::Report), move |_, cx| {
                let _ = me_r2.update(cx, |this, cx| {
                    this.right = if this.right == Some(RightTab::Report) { None } else { Some(RightTab::Report) };
                    cx.notify();
                });
            }))
            .child(div().flex_1())
            .child(rail_icon("st-r-exp", IconName::Info, self.right == Some(RightTab::Explain), move |_, cx| {
                let _ = me_r3.update(cx, |this, cx| {
                    this.right = if this.right == Some(RightTab::Explain) { None } else { Some(RightTab::Explain) };
                    cx.notify();
                });
            }))
            .child(rail_icon("st-r-ses", IconName::Clock, self.right == Some(RightTab::Session), move |_, cx| {
                let _ = me_r4.update(cx, |this, cx| {
                    this.right = if this.right == Some(RightTab::Session) { None } else { Some(RightTab::Session) };
                    cx.notify();
                });
            }));

        // ---- Collapsible Bottom `{ } Session & pipeline` Drawer ----
        let json_drawer = self.json_drawer.then(|| {
            let text = match self.json_tab {
                JsonDrawerTab::Session => serde_json::to_string_pretty(&vm.session).unwrap_or_default(),
                JsonDrawerTab::Pipeline => serde_json::to_string_pretty(&vm.session.compile_pipeline()).unwrap_or_default(),
            };
            let me_j1 = cx.entity().downgrade();
            let me_j2 = cx.entity().downgrade();
            let me_jc = cx.entity().downgrade();
            v_flex()
                .h(px(190.0))
                .flex_none()
                .bg(color::raised())
                .border_t_1()
                .border_color(color::border())
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .px(px(theme::MD))
                        .py(px(4.0))
                        .border_b_1()
                        .border_color(color::border())
                        .child(
                            h_flex()
                                .gap(px(theme::XS))
                                .child(chip("st-j-ses", "session.json", self.json_tab == JsonDrawerTab::Session, move |_, cx| {
                                    let _ = me_j1.update(cx, |this, cx| {
                                        this.json_tab = JsonDrawerTab::Session;
                                        cx.notify();
                                    });
                                }))
                                .child(chip("st-j-pipe", "pipeline.json", self.json_tab == JsonDrawerTab::Pipeline, move |_, cx| {
                                    let _ = me_j2.update(cx, |this, cx| {
                                        this.json_tab = JsonDrawerTab::Pipeline;
                                        cx.notify();
                                    });
                                })),
                        )
                        .child(
                            Button::new("st-j-close").ghost().xsmall().label("×").on_click(move |_, _, cx| {
                                let _ = me_jc.update(cx, |this, cx| {
                                    this.json_drawer = false;
                                    cx.notify();
                                });
                            }),
                        ),
                )
                .child(
                    div()
                        .id("st-json-scroll")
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

        // CRITICAL: `.items_stretch()` on the main horizontal row so all columns fill 100% height!
        v_flex()
            .size_full()
            .child(menu_row)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(left_rail)
                    .children(left_panel)
                    .child(center_dock)
                    .children(right_panel)
                    .child(right_rail),
            )
            .children(json_drawer)
            .into_any_element()
    }
}
