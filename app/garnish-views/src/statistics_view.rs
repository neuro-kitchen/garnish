//! Statistics workspace: analysis first.
//!
//! - Left: the analysis (the op, listed by the question it answers, the guide's picks marked),
//!   what it compares (its inputs by role: the dependent variable, the factor, x and y, …), its
//!   options, the checks on its data, Run.
//! - Centre: its plots in a dock: the kinds the analysis allows (an ANOVA's box, violin, strip or
//!   bar; a regression's scatter), drawing its inputs.
//! - Right: Results, the selected plot's look, For the paper (copy on hover), Explain (the op's
//!   document), the session's runs.
//!
//! The analysis runs through the runtime ([`Workbench::run_analysis`]); a plot is drawn off the UI
//! thread when something it shows changed ([`Workbench::refresh_views`]).

use std::collections::HashSet;

use garnish_viewmodels::analysis::{op_options, op_title as analysis_op_title};
use garnish_viewmodels::operations::roles::{self, ColumnKind};
use garnish_viewmodels::session::{AnalysisDoc, StatViewDoc, build_paper_report};
use kitchen_contract::{ParamKind, ParamValue};
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::tooltip::Tooltip;
use gpui::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, AppContext as _, ClipboardItem, Context, Entity, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::{MenuSelect, TextView};

use crate::{SharedVm, Workbench, WorkbenchEvent, render_table_grid};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LeftTab {
    Analysis,
    Source,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RightTab {
    Results,
    Plot,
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
    wb: SharedVm,
    left: Option<LeftTab>,
    right: Option<RightTab>,
    dock: Entity<crate::studio_dock::StudioDock>,
    plot_settings: Entity<crate::plot_settings::PlotSettingsPanel>,
    json_open: bool,
    json_tab: JsonTab,
    /// The explainer shown, and the op it was made for.
    explain: Option<(String, Entity<TextView>)>,
    /// The block last copied (its "Copied" mark).
    copied: Option<&'static str>,
    /// The op groups shown open (every group is freely collapsible, including the first).
    open_groups: HashSet<&'static str>,
    /// Collapsible state of the "Checked on this data" diagnostics card.
    checks_open: bool,
    _sub: Subscription,
}

impl StatisticsWorkspace {
    pub fn new(wb: SharedVm, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let dock = cx.new(|cx| crate::studio_dock::StudioDock::new("garnish-stats-dock", wb.clone(), crate::studio_dock::Scope::Analysis, None, window, cx));
        let plot_settings = cx.new(|cx| crate::plot_settings::PlotSettingsPanel::new(wb.clone(), cx));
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
        // Whatever changed, the views that show it are drawn again (off the UI thread)
        let sub = cx.observe(&wb, |this, _, cx| {
            Workbench::refresh_views(&this.wb, cx);
            cx.notify();
        });
        Workbench::refresh_views(&wb, cx);
        Self {
            wb,
            left: Some(LeftTab::Analysis),
            right: Some(RightTab::Results),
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

fn caps(label: &'static str) -> gpui::Div {
    div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text_muted()).child(label)
}

/// Material 3 Expressive tonal surface card for the Statistics inspector.
fn m3_card() -> gpui::Div {
    v_flex()
        .w_full()
        .p(px(12.0))
        .gap(px(8.0))
        .bg(color::raised())
        .border_1()
        .border_color(color::border())
        .rounded(px(theme::RADIUS_LG))
}

/// A selectable Paprika tonal pill (no harsh solid white fill).
fn pill(id: impl Into<SharedString>, label: impl Into<SharedString>, active: bool, on_click: impl Fn(&mut Window, &mut gpui::App) + 'static) -> impl IntoElement {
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

/// A rail button with Paprika active highlight and tooltip.
fn rail(id: &'static str, icon: IconName, tip: &'static str, active: bool, on_click: impl Fn(&mut Window, &mut gpui::App) + 'static) -> impl IntoElement {
    div()
        .id(id)
        .w(px(30.0))
        .h(px(30.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(theme::RADIUS_SM))
        .bg(if active { color::accent() } else { gpui::transparent_black() })
        .text_color(if active { color::on_accent() } else { color::text_muted() })
        .cursor_pointer()
        .hover(|d| if active { d } else { d.bg(color::hover()) })
        .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(Icon::new(icon).small())
}

/// A label over its control (inputs: their names are long).
fn stacked(label: impl Into<SharedString>, control: AnyElement) -> gpui::Div {
    v_flex().w_full().gap(px(3.0)).child(div().text_xs().text_color(color::text_muted()).truncate().child(label.into())).child(control)
}

/// A row: a label and its control.
fn field(label: &'static str, control: AnyElement) -> gpui::Div {
    h_flex()
        .w_full()
        .gap(px(theme::SM))
        .items_center()
        .child(div().flex_none().w(px(64.0)).truncate().text_xs().text_color(color::text_muted()).child(label))
        .child(div().flex_1().min_w_0().child(control))
}

impl StatisticsWorkspace {
    /// The op list: groups by question, every group freely collapsible on click.
    fn op_list(&self, a: &AnalysisDoc, suggested: &[(String, String)], cx: &mut Context<Self>) -> AnyElement {
        let id = a.id;
        let mut col = v_flex().gap(px(3.0));
        for (group, ops) in roles::groups() {
            let has_sel = ops.contains(&a.op.as_str());
            let open = self.open_groups.contains(group);
            let picks = ops.iter().filter(|o| suggested.iter().any(|s| s.0 == **o)).count();
            let me = cx.entity().downgrade();
            col = col.child(
                h_flex()
                    .id(SharedString::from(format!("st-grp-{group}")))
                    .gap(px(6.0))
                    .px(px(6.0))
                    .py(px(5.0))
                    .items_center()
                    .rounded(px(theme::RADIUS_SM))
                    .bg(if has_sel && !open { color::selection() } else { color::canvas() })
                    .cursor_pointer()
                    .hover(|d| d.bg(color::hover()))
                    .on_click(move |_, _, cx| {
                        let _ = me.update(cx, |this, cx| {
                            if !this.open_groups.remove(group) {
                                this.open_groups.insert(group);
                            }
                            cx.notify();
                        });
                    })
                    .child(Icon::new(if open { IconName::ChevronDown } else { IconName::ChevronRight }).xsmall().text_color(color::text_muted()))
                    .child(div().flex_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(if has_sel || open { color::text() } else { color::text_muted() }).child(group))
                    .when(picks > 0, |d| {
                        d.child(
                            div()
                                .px(px(6.0))
                                .py(px(1.0))
                                .rounded(px(theme::RADIUS_SM))
                                .bg(color::selection())
                                .text_xs()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(color::accent_mark())
                                .child(format!("{picks} fit")),
                        )
                    }),
            );
            if !open {
                continue;
            }
            for op in ops {
                let on = a.op == op;
                let why = suggested.iter().find(|s| s.0 == op).map(|s| s.1.clone());
                let wb = self.wb.clone();
                col = col.child(
                    h_flex()
                        .id(SharedString::from(format!("st-op-{op}")))
                        .ml(px(12.0))
                        .px(px(theme::SM))
                        .py(px(5.0))
                        .gap(px(6.0))
                        .items_center()
                        .rounded(px(theme::RADIUS_SM))
                        .border_1()
                        .border_color(if on { color::accent() } else { gpui::transparent_black() })
                        .bg(if on { color::selection() } else { gpui::transparent_black() })
                        .hover(|d| d.bg(color::hover()))
                        .cursor_pointer()
                        .when_some(why.clone(), |d, why| d.tooltip(move |window, cx| Tooltip::new(why.clone()).build(window, cx)))
                        .on_click(move |_, _, cx| {
                            wb.update(cx, |w, cx| {
                                w.vm.edit_analysis(id, |a| a.op = op.to_string());
                                cx.notify();
                            });
                        })
                        .child(div().flex_1().min_w_0().truncate().text_xs().font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL }).text_color(if on { color::text() } else { color::text_muted() }).child(analysis_op_title(op)))
                        .when(why.is_some(), |d| d.child(div().flex_none().size(px(6.0)).rounded_full().bg(color::accent_mark()))),
                );
            }
        }
        col.into_any_element()
    }

    /// The inputs: one field per role, offering only the columns of its kind.
    fn inputs(&self, a: &AnalysisDoc, cx: &mut Context<Self>) -> AnyElement {
        let vm = &self.wb.read(cx).vm;
        let id = a.id;
        let mut col = v_flex().gap(px(theme::SM));
        for role in roles::inputs(&a.op) {
            let pool = vm.eligible_columns(role.kind);
            let cur = a.inputs.get(role.param).cloned().unwrap_or_default();
            let param = role.param;
            let control: AnyElement = if role.kind == ColumnKind::NumericList {
                let chosen: Vec<String> = cur.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.0))
                    .children(pool.iter().map(|c| {
                        let on = chosen.contains(c);
                        let (wb, c2) = (self.wb.clone(), c.clone());
                        pill(format!("st-in-{id}-{param}-{c}"), c.clone(), on, move |_, cx| {
                            let c2 = c2.clone();
                            wb.update(cx, |w, cx| {
                                w.vm.edit_analysis(id, move |a| {
                                    let mut cols: Vec<String> = a.inputs.get(param).map(|s| s.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
                                    if let Some(i) = cols.iter().position(|x| *x == c2) {
                                        cols.remove(i);
                                    } else {
                                        cols.push(c2);
                                    }
                                    a.inputs.insert(param.to_string(), cols.join(", "));
                                });
                                cx.notify();
                            });
                        })
                    }))
                    .into_any_element()
            } else if pool.is_empty() {
                div()
                    .text_xs()
                    .text_color(color::warning())
                    .child(match role.kind {
                        ColumnKind::TwoLevels => "No column with exactly two groups",
                        ColumnKind::Categorical => "No categorical column",
                        _ => "No numeric column",
                    })
                    .into_any_element()
            } else {
                let mut labels: Vec<SharedString> = Vec::new();
                if role.optional {
                    labels.push("none".into());
                }
                labels.extend(pool.iter().cloned().map(SharedString::from));
                let at = pool.iter().position(|c| *c == cur).map(|i| i + usize::from(role.optional)).or(role.optional.then_some(0));
                let (wb, opt) = (self.wb.clone(), role.optional);
                MenuSelect::new(SharedString::from(format!("st-in-{id}-{param}")), labels, at, move |i, _, cx| {
                    let pick = if opt && i == 0 { String::new() } else { pool.get(i - usize::from(opt)).cloned().unwrap_or_default() };
                    wb.update(cx, |w, cx| {
                        w.vm.edit_analysis(id, move |a| {
                            a.inputs.insert(param.to_string(), pick);
                        });
                        cx.notify();
                    });
                })
                .placeholder("Choose a column")
                .into_any_element()
            };
            col = col.child(stacked(role.label, control));
        }
        col.into_any_element()
    }

    /// The options: the op's other parameters (choices, switches, numbers).
    fn options(&self, a: &AnalysisDoc) -> Option<AnyElement> {
        let specs = op_options(&a.op);
        if specs.is_empty() {
            return None;
        }
        let id = a.id;
        let mut col = v_flex().gap(px(theme::SM));
        for spec in specs {
            let cur = a.options.get(&spec.name).cloned().unwrap_or_else(|| spec.default.clone());
            let name = spec.name.clone();
            let label = name.replace('_', " ");
            let set = {
                let wb = self.wb.clone();
                move |name: String, v: ParamValue, cx: &mut gpui::App| {
                    wb.update(cx, |w, cx| {
                        w.vm.edit_analysis(id, move |a| {
                            a.options.insert(name, v);
                        });
                        cx.notify();
                    });
                }
            };
            let control: Option<AnyElement> = match (&spec.kind, &cur) {
                (ParamKind::Choice { options }, _) => {
                    let at = match &cur {
                        ParamValue::Text(t) => options.iter().position(|o| o == t),
                        _ => None,
                    };
                    let opts = options.clone();
                    Some(
                        MenuSelect::new(SharedString::from(format!("st-opt-{id}-{name}")), options.iter().cloned().map(SharedString::from).collect(), at, move |i, _, cx| {
                            if let Some(o) = opts.get(i).cloned() {
                                set(name.clone(), ParamValue::Text(o), cx);
                            }
                        })
                        .into_any_element(),
                    )
                }
                (ParamKind::Switch, ParamValue::Switch(on)) => {
                    let on = *on;
                    Some(Checkbox::new(SharedString::from(format!("st-opt-{id}-{name}"))).checked(on).on_click(move |v: &bool, _, cx| set(name.clone(), ParamValue::Switch(*v), cx)).into_any_element())
                }
                (ParamKind::Integer { min, max }, ParamValue::Integer(v)) => {
                    let (v, lo, hi) = (*v, min.unwrap_or(i64::MIN), max.unwrap_or(i64::MAX));
                    let (s1, n1) = (set.clone(), name.clone());
                    Some(
                        h_flex()
                            .gap(px(4.0))
                            .items_center()
                            .child(Button::new(SharedString::from(format!("st-opt-{id}-{name}-dn"))).ghost().xsmall().icon(Icon::new(IconName::Minus)).on_click(move |_, _, cx| s1(n1.clone(), ParamValue::Integer((v - 1).clamp(lo, hi)), cx)))
                            .child(div().w(px(40.0)).text_center().text_xs().font_family(theme::fonts::MONO).text_color(color::text()).child(v.to_string()))
                            .child(Button::new(SharedString::from(format!("st-opt-{id}-{name}-up"))).ghost().xsmall().icon(Icon::new(IconName::Plus)).on_click(move |_, _, cx| set(name.clone(), ParamValue::Integer((v + 1).clamp(lo, hi)), cx)))
                            .into_any_element(),
                    )
                }
                (ParamKind::Number { min, max, .. }, ParamValue::Number(v)) => {
                    let v = *v;
                    let step = if v.abs() < 1.0 { 0.01 } else { 1.0 };
                    let (lo, hi) = (min.unwrap_or(f64::MIN), max.unwrap_or(f64::MAX));
                    let (s1, n1) = (set.clone(), name.clone());
                    Some(
                        h_flex()
                            .gap(px(4.0))
                            .items_center()
                            .child(Button::new(SharedString::from(format!("st-opt-{id}-{name}-dn"))).ghost().xsmall().icon(Icon::new(IconName::Minus)).on_click(move |_, _, cx| s1(n1.clone(), ParamValue::Number((((v - step) * 1e6).round() / 1e6).clamp(lo, hi)), cx)))
                            .child(div().w(px(48.0)).text_center().text_xs().font_family(theme::fonts::MONO).text_color(color::text()).child(format!("{v}")))
                            .child(Button::new(SharedString::from(format!("st-opt-{id}-{name}-up"))).ghost().xsmall().icon(Icon::new(IconName::Plus)).on_click(move |_, _, cx| set(name.clone(), ParamValue::Number((((v + step) * 1e6).round() / 1e6).clamp(lo, hi)), cx)))
                            .into_any_element(),
                    )
                }
                _ => None,
            };
            if let Some(c) = control {
                let row = stacked(label, c);
                col = col.child(if spec.hint.is_empty() {
                    row.into_any_element()
                } else {
                    let hint = spec.hint.clone();
                    div().id(SharedString::from(format!("st-opt-row-{id}-{}", spec.name))).tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx)).child(row).into_any_element()
                });
            }
        }
        Some(col.into_any_element())
    }

    /// The analysis: which one, its op, its inputs, its options, its checks, Run.
    fn analysis_panel(&self, plot: Option<&StatViewDoc>, cx: &mut Context<Self>) -> AnyElement {
        let (analyses, selected) = {
            let vm = &self.wb.read(cx).vm;
            (vm.session.analyses.clone(), vm.selected_analysis().cloned())
        };
        // Which analysis: the session's, and a new one
        let mut names: Vec<SharedString> = analyses.iter().map(|a| SharedString::from(a.title())).collect();
        names.push("+ New analysis".into());
        let at = selected.as_ref().and_then(|s| analyses.iter().position(|a| a.id == s.id));
        let (wb_sel, ids) = (self.wb.clone(), analyses.iter().map(|a| a.id).collect::<Vec<_>>());
        let which = MenuSelect::new("st-analysis", names, at, move |i, _, cx| {
            wb_sel.update(cx, |w, cx| {
                match ids.get(i) {
                    Some(id) => w.vm.selected_analysis_id = *id,
                    None => {
                        let op = w.vm.selected_analysis().map(|a| a.op.clone()).unwrap_or_else(|| "garnish:welch_anova".into());
                        w.vm.new_analysis(&op);
                    }
                }
                cx.notify();
            });
        });
        let head = h_flex().gap(px(4.0)).items_center().child(div().flex_1().min_w_0().child(which)).when_some(selected.as_ref().filter(|_| analyses.len() > 1).map(|a| a.id), |d, id| {
            let wb = self.wb.clone();
            d.child(Button::new("st-analysis-rm").ghost().xsmall().icon(Icon::new(IconName::Delete)).tooltip("Remove this analysis and its plots").on_click(move |_, _, cx| {
                wb.update(cx, |w, cx| {
                    w.vm.remove_analysis(id);
                    cx.notify();
                });
            }))
        });
        let Some(a) = selected else {
            return v_flex().w(px(300.0)).h_full().flex_none().p(px(theme::MD)).gap(px(theme::SM)).bg(color::panel()).border_r_1().border_color(color::border()).child(caps("ANALYSIS")).child(head).into_any_element();
        };
        let (suggested, checks, providers, busy, ready) = {
            let w = self.wb.read(cx);
            (w.vm.analysis_suggestions(&a), w.vm.analysis_checks(a.id), w.vm.available_providers(), w.busy, a.ready())
        };
        let ops = self.op_list(&a, &suggested, cx);
        let inputs = self.inputs(&a, cx);
        let options = self.options(&a);
        let id = a.id;
        let prov_at = providers.iter().position(|p| *p == a.provider).or(Some(0));
        let (wb_p, prov_list) = (self.wb.clone(), providers.clone());
        let provider = MenuSelect::new(SharedString::from(format!("st-prov-{id}")), providers.into_iter().map(SharedString::from).collect(), prov_at, move |i, _, cx| {
            if let Some(p) = prov_list.get(i).cloned() {
                wb_p.update(cx, |w, cx| {
                    w.vm.edit_analysis(id, move |a| a.provider = p);
                    cx.notify();
                });
            }
        });
        let (wb_run, wb_fig) = (self.wb.clone(), self.wb.clone());
        let plot_id = plot.map(|p| p.id);
        let checks_open = self.checks_open;
        let check_list: Vec<_> = checks;
        let pass_count = check_list.iter().filter(|c| c.pass).count();
        let total_checks = check_list.len();
        let me_chk = cx.entity().downgrade();

        let checks_card = {
            let mut card = m3_card().child(
                h_flex()
                    .id("st-checks-hdr")
                    .w_full()
                    .gap(px(6.0))
                    .items_center()
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        let _ = me_chk.update(cx, |this, cx| {
                            this.checks_open = !this.checks_open;
                            cx.notify();
                        });
                    })
                    .child(Icon::new(if checks_open { IconName::ChevronDown } else { IconName::ChevronRight }).xsmall().text_color(color::text_muted()))
                    .child(div().flex_1().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child("Checked on this data"))
                    .when(total_checks > 0, |d| {
                        d.child(
                            div()
                                .px(px(6.0))
                                .py(px(1.0))
                                .rounded(px(theme::RADIUS_SM))
                                .bg(color::canvas())
                                .text_xs()
                                .font_family(theme::fonts::MONO)
                                .text_color(if pass_count == total_checks { color::success() } else { color::warning() })
                                .child(format!("{pass_count}/{total_checks}")),
                        )
                    }),
            );
            if checks_open {
                for c in check_list {
                    card = card.child(
                        h_flex()
                            .gap(px(theme::SM))
                            .items_start()
                            .child(div().mt(px(5.0)).flex_none().size(px(7.0)).rounded_full().bg(if c.pass { color::success() } else { color::warning() }))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(color::text()).child(format!("{} · {}", c.name, c.value)))
                                    .child(div().text_xs().text_color(color::text_muted()).child(c.note)),
                            ),
                    );
                }
                if !ready {
                    card = card.child(div().text_xs().text_color(color::text_muted()).child("Choose what it compares to check its data."));
                }
            }
            card
        };

        v_flex()
            .w(px(320.0))
            .h_full()
            .flex_none()
            .min_h_0()
            .bg(color::panel())
            .border_r_1()
            .border_color(color::border())
            .child(
                div().id("st-left").flex_1().min_h_0().overflow_y_scroll().p(px(10.0)).child(
                    v_flex()
                        .gap(px(10.0))
                        .child(m3_card().child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child("Analysis")).child(head))
                        .child(m3_card().child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child("Test or model")).child(ops))
                        .child(
                            m3_card()
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child("Variables"))
                                .child(inputs)
                                .children(options.map(|o| v_flex().pt(px(6.0)).gap(px(6.0)).border_t_1().border_color(color::border()).child(caps("OPTIONS")).child(o))),
                        )
                        .child(checks_card),
                ),
            )
            .child(
                v_flex()
                    .flex_none()
                    .p(px(theme::MD))
                    .gap(px(theme::SM))
                    .bg(color::raised())
                    .border_t_1()
                    .border_color(color::border())
                    .child(field("Provider", provider.into_any_element()))
                    .child(
                        h_flex()
                            .gap(px(theme::SM))
                            .child(
                                div()
                                    .id("st-run")
                                    .px(px(12.0))
                                    .py(px(6.0))
                                    .rounded(px(theme::RADIUS_SM))
                                    .bg(if !ready || busy { color::control() } else { color::accent() })
                                    .text_color(if !ready || busy { color::text_muted() } else { color::on_accent() })
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .flex()
                                    .items_center()
                                    .gap(px(5.0))
                                    .when(ready && !busy, |d| {
                                        d.cursor_pointer().on_click(move |_, _, cx| Workbench::run_analysis(&wb_run, id, cx))
                                    })
                                    .child(Icon::new(IconName::Play).xsmall())
                                    .child(if busy { "Running…" } else { "Run" }),
                            )
                            .child(Button::new("st-fig").outline().small().icon(Icon::new(kitchen_ui::icons::standard::FILE_IMAGE)).label("Make figure").disabled(plot_id.is_none()).tooltip("A figure of the selected plot, with this result").on_click(move |_, _, cx| {
                                let Some(pid) = plot_id else { return };
                                wb_fig.update(cx, |w, cx| {
                                    match w.vm.view_figure_for_paper(pid) {
                                        Ok(()) => cx.emit(WorkbenchEvent::ShowFigures),
                                        Err(e) => w.vm.error = Some(e),
                                    }
                                    cx.notify();
                                });
                            })),
                    ),
            )
            .into_any_element()
    }

    /// A block of text for the paper, with its copy button shown on hover.
    fn copy_block(&self, key: &'static str, title: &'static str, text: String, mono: bool, cx: &mut Context<Self>) -> AnyElement {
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

    fn right_panel(&mut self, view: Option<&StatViewDoc>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let tab = self.right?;
        let view = view.cloned();
        let op_title = |id: &str| garnish_viewmodels::op_title(id);
        let (title, body): (String, AnyElement) = match tab {
            RightTab::Results => {
                let vm = &self.wb.read(cx).vm;
                let a = vm.selected_analysis().cloned()?;
                let res: AnyElement = match vm.analysis_result(a.id).cloned() {
                    Some(Ok(e)) => v_flex()
                        .gap(px(theme::SM))
                        .child(div().text_sm().font_family(theme::fonts::MONO).text_color(color::accent_mark()).child(e.headline.clone()))
                        .children(e.grid.as_ref().map(|g| div().h(px(260.0)).child(render_table_grid("st-res-grid", g))))
                        .into_any_element(),
                    Some(Err(e)) => div().text_xs().text_color(color::danger()).child(e).into_any_element(),
                    None => div().text_xs().text_color(color::text_muted()).child("Run the analysis to see its result here.").into_any_element(),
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
                (op_title(&op), self.explain.as_ref().map(|(_, tv)| tv.clone().into_any_element()).unwrap_or_else(|| div().into_any_element()))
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
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).truncate().child(e.title.clone()))
                                .child(div().text_xs().font_family(theme::fonts::MONO).text_color(color::accent_mark()).child(e.headline.clone()))
                        }))
                        .child(div().text_xs().text_color(color::text_muted()).child("Every run is kept in .garnish/runs with its inputs; the same run again is reused."))
                        .into_any_element(),
                )
            }
        };
        let label = match tab {
            RightTab::Results => "RESULTS",
            RightTab::Plot => "PLOT",
            RightTab::Report => "FOR THE PAPER",
            RightTab::Explain => "EXPLAIN",
            RightTab::Session => "THIS SESSION",
        };
        Some(
            v_flex()
                .w(px(340.0))
                .h_full()
                .flex_none()
                .min_h_0()
                .bg(color::panel())
                .border_l_1()
                .border_color(color::border())
                .child(v_flex().px(px(theme::MD)).py(px(theme::SM)).bg(color::raised()).border_b_1().border_color(color::border()).child(caps(label)).child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).truncate().child(title)))
                .child(div().id("st-right").flex_1().min_h_0().overflow_y_scroll().p(px(theme::MD)).child(body))
                .into_any_element(),
        )
    }
}

impl Render for StatisticsWorkspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (has_table, selected, palettes, active_pal) = {
            let vm = &self.wb.read(cx).vm;
            // The selected plot, when it is the analysis's; else its first
            let plots: Vec<StatViewDoc> = vm.selected_analysis().map(|a| vm.analysis_plots(a.id).into_iter().cloned().collect()).unwrap_or_default();
            let sel = plots.iter().find(|v| v.id == vm.selected_view_id).or_else(|| plots.first()).cloned();
            (vm.active_table.is_some(), sel, vm.palettes.clone(), vm.active_palette().name.clone())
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
                        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child("No table open"))
                        .child(div().text_sm().text_color(color::text_muted()).child("Open a table, or start from an example, to plot and test it."))
                        .child(Button::new("st-open").primary().small().label("Open a table…").on_click(move |_, _, cx| wb.update(cx, |_, cx| cx.emit(WorkbenchEvent::OpenPicker)))),
                )
                .into_any_element();
        }

        // ---- The pane's tool bar (the frame's menu row stays the frame's) ----
        let dock_add = self.dock.clone();
        let add_plot = Button::new("st-add-plot").outline().xsmall().icon(Icon::new(IconName::Plus)).label("Add plot…").tooltip("Add a plot, or arrange the views").on_click(move |_, window, cx| dock_add.update(cx, |d, cx| d.open_dialog(window, cx)));
        let mut names: Vec<SharedString> = palettes.iter().map(|p| SharedString::from(p.name.clone())).collect();
        names.push("+ Create new…".into());
        let pal_at = palettes.iter().position(|p| p.name == active_pal);
        let (wb_pal, list) = (self.wb.clone(), palettes.clone());
        let palette = MenuSelect::new("st-palette", names, pal_at, move |i, _, cx| match list.get(i) {
            Some(p) => {
                let name = p.name.clone();
                wb_pal.update(cx, |w, cx| {
                    w.vm.select_palette(name);
                    cx.notify();
                });
            }
            None => wb_pal.update(cx, |_, cx| cx.emit(WorkbenchEvent::OpenPaletteCreator)),
        });
        let me_json = cx.entity().downgrade();
        let menu_row = h_flex()
            .flex_none()
            .h(px(34.0))
            .px(px(theme::SM))
            .gap(px(theme::SM))
            .items_center()
            .bg(color::panel())
            .border_b_1()
            .border_color(color::border())
            .child(add_plot)
            .child(div().w(px(1.0)).h(px(18.0)).bg(color::border()))
            .child(div().text_xs().text_color(color::text_muted()).child("Palette"))
            .child(div().w(px(170.0)).child(palette))
            .child(div().flex_1())
            .child(Button::new("st-json").ghost().xsmall().label("{ } Session & pipeline").on_click(move |_, _, cx| {
                let _ = me_json.update(cx, |this, cx| {
                    this.json_open = !this.json_open;
                    cx.notify();
                });
            }));

        // ---- Rails ----
        let tab_button = |id: &'static str, icon: IconName, tip: &'static str, tab: LeftTab, this: &Self, cx: &mut Context<Self>| {
            let me = cx.entity().downgrade();
            rail(id, icon, tip, this.left == Some(tab), move |_, cx| {
                let _ = me.update(cx, |this, cx| {
                    this.left = if this.left == Some(tab) { None } else { Some(tab) };
                    cx.notify();
                });
            })
        };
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
            .child(tab_button("st-l-analysis", IconName::SlidersHorizontal, "The analysis: test, what it compares, options", LeftTab::Analysis, self, cx))
            .child(tab_button("st-l-src", IconName::Table, "The table's columns", LeftTab::Source, self, cx));
        let right_button = |id: &'static str, icon: IconName, tip: &'static str, tab: RightTab, this: &Self, cx: &mut Context<Self>| {
            let me = cx.entity().downgrade();
            rail(id, icon, tip, this.right == Some(tab), move |_, cx| {
                let _ = me.update(cx, |this, cx| {
                    this.right = if this.right == Some(tab) { None } else { Some(tab) };
                    cx.notify();
                });
            })
        };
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
            .child(right_button("st-r-res", IconName::FileText, "Results", RightTab::Results, self, cx))
            .child(right_button("st-r-plot", IconName::Palette, "The selected plot's look", RightTab::Plot, self, cx))
            .child(right_button("st-r-rep", IconName::CodeXml, "For the paper", RightTab::Report, self, cx))
            .child(right_button("st-r-exp", IconName::Info, "Explain the test", RightTab::Explain, self, cx))
            .child(right_button("st-r-ses", IconName::Clock, "This session's runs", RightTab::Session, self, cx));

        let left = match (self.left, selected.as_ref()) {
            (Some(LeftTab::Analysis), plot) => Some(self.analysis_panel(plot, cx)),
            (Some(LeftTab::Source), _) => {
                let vm = &self.wb.read(cx).vm;
                let loaded = vm.active_table.as_ref().expect("table");
                Some(
                    v_flex()
                        .w(px(240.0))
                        .h_full()
                        .flex_none()
                        .gap(px(theme::SM))
                        .p(px(theme::MD))
                        .bg(color::panel())
                        .border_r_1()
                        .border_color(color::border())
                        .child(caps("TABLE"))
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).truncate().child(loaded.name.clone()))
                        .child(div().text_xs().text_color(color::text_muted()).child(format!("{} rows · {} columns", loaded.preview.total_rows, loaded.columns.len())))
                        .children(loaded.columns.iter().map(|c| {
                            h_flex()
                                .gap(px(theme::SM))
                                .px(px(theme::SM))
                                .py(px(4.0))
                                .bg(color::raised())
                                .rounded(px(theme::RADIUS_SM))
                                .child(div().flex_1().min_w_0().truncate().text_xs().font_family(theme::fonts::MONO).text_color(color::text()).child(c.name.clone()))
                                .child(div().flex_none().text_xs().text_color(color::text_muted()).child(garnish_viewmodels::role_label(c.role)))
                        }))
                        .into_any_element(),
                )
            }
            _ => None,
        };

        // ---- The dock: every view a tab, split and arranged by dragging ----
        let center = div().flex_1().min_w_0().h_full().p(px(theme::PANE_GAP)).bg(color::chrome()).child(self.dock.clone());
        let right = self.right_panel(selected.as_ref(), cx);

        // ---- The session and its pipeline (made only while shown) ----
        let json = self.json_open.then(|| {
            let vm = &self.wb.read(cx).vm;
            let text = match self.json_tab {
                JsonTab::Session => serde_json::to_string_pretty(&vm.session).unwrap_or_default(),
                JsonTab::Pipeline => vm.session.compile_pipeline().to_json(),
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
                        .child(Button::new("st-j-close").ghost().xsmall().icon(Icon::new(IconName::Close)).tooltip("Hide").on_click(move |_, _, cx| {
                            let _ = mc.update(cx, |t, cx| {
                                t.json_open = false;
                                cx.notify();
                            });
                        })),
                )
                .child(div().id("st-json").flex_1().min_h_0().overflow_y_scroll().p(px(theme::SM)).text_xs().font_family(theme::fonts::MONO).text_color(color::text()).child(text))
        });

        v_flex()
            .size_full()
            .child(menu_row)
            .child(div().flex().flex_row().items_stretch().flex_1().min_h_0().w_full().child(left_rail).children(left).child(center).children(right).child(right_rail))
            .children(json)
            .into_any_element()
    }
}
