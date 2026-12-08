//! Left Material 3 Expressive Analysis inspector (Analysis, Test or model, Variables, Checks, Run).

use garnish_app_viewmodels::analysis::{op_options, op_title as analysis_op_title};
use garnish_app_viewmodels::operations::roles::{self, ColumnKind};
use garnish_app_viewmodels::session::{AnalysisDoc, ViewDoc};
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::tooltip::Tooltip;
use gpui::component::{Disableable as _, Icon, Sizable as _, h_flex, v_flex};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use kitchen_contract::{ParamKind, ParamValue};
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::MenuSelect;

use super::{StatisticsWorkspace, caps, pill, stacked};
use crate::{Workbench, WorkbenchEvent};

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
                    .child(
                        Icon::new(if open { IconName::ChevronDown } else { IconName::ChevronRight })
                            .xsmall()
                            .text_color(color::text_muted()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if has_sel || open { color::text() } else { color::text_muted() })
                            .child(group),
                    )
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
                        .when_some(why.clone(), |d, why| {
                            d.tooltip(move |window, cx| Tooltip::new(why.clone()).build(window, cx))
                        })
                        .on_click(move |_, _, cx| {
                            wb.update(cx, |w, cx| {
                                w.vm.edit_analysis(id, |a| a.op = op.to_string());
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                                .text_color(if on { color::text() } else { color::text_muted() })
                                .child(analysis_op_title(op)),
                        )
                        .when(why.is_some(), |d| {
                            d.child(div().flex_none().size(px(6.0)).rounded_full().bg(color::accent_mark()))
                        }),
                );
            }
        }
        col.into_any_element()
    }

    /// The inputs: one field per role, offering only the columns of its kind.
    pub(super) fn inputs(&self, a: &AnalysisDoc, cx: &mut Context<Self>) -> AnyElement {
        let vm = &self.wb.read(cx).vm;
        let id = a.id;
        let mut col = v_flex().gap(px(theme::SM));
        for role in roles::inputs(&a.op) {
            let pool = vm.eligible_columns(role.kind);
            let cur = a.inputs.get(role.param).cloned().unwrap_or_default();
            let param = role.param;
            let control: AnyElement = if role.kind == ColumnKind::NumericList {
                let chosen: Vec<String> =
                    cur.split(',').map(|c| c.trim().to_string()).filter(|c| !c.is_empty()).collect();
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
                                    let mut cols: Vec<String> = a
                                        .inputs
                                        .get(param)
                                        .map(|s| {
                                            s.split(',')
                                                .map(|x| x.trim().to_string())
                                                .filter(|x| !x.is_empty())
                                                .collect()
                                        })
                                        .unwrap_or_default();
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
                let at = pool
                    .iter()
                    .position(|c| *c == cur)
                    .map(|i| i + usize::from(role.optional))
                    .or(role.optional.then_some(0));
                let (wb, opt) = (self.wb.clone(), role.optional);
                MenuSelect::new(SharedString::from(format!("st-in-{id}-{param}")), labels, at, move |i, _, cx| {
                    let pick = if opt && i == 0 {
                        String::new()
                    } else {
                        pool.get(i - usize::from(opt)).cloned().unwrap_or_default()
                    };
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
    pub(super) fn options(&self, a: &AnalysisDoc) -> Option<AnyElement> {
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
                        MenuSelect::new(
                            SharedString::from(format!("st-opt-{id}-{name}")),
                            options.iter().cloned().map(SharedString::from).collect(),
                            at,
                            move |i, _, cx| {
                                if let Some(o) = opts.get(i).cloned() {
                                    set(name.clone(), ParamValue::Text(o), cx);
                                }
                            },
                        )
                        .into_any_element(),
                    )
                }
                (ParamKind::Switch, ParamValue::Switch(on)) => {
                    let on = *on;
                    Some(
                        Checkbox::new(SharedString::from(format!("st-opt-{id}-{name}")))
                            .checked(on)
                            .on_click(move |v: &bool, _, cx| set(name.clone(), ParamValue::Switch(*v), cx))
                            .into_any_element(),
                    )
                }
                (ParamKind::Integer { min, max }, ParamValue::Integer(v)) => {
                    let (v, lo, hi) = (*v, min.unwrap_or(i64::MIN), max.unwrap_or(i64::MAX));
                    let (s1, n1) = (set.clone(), name.clone());
                    Some(
                        h_flex()
                            .gap(px(4.0))
                            .items_center()
                            .child(
                                Button::new(SharedString::from(format!("st-opt-{id}-{name}-dn")))
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::Minus))
                                    .on_click(move |_, _, cx| {
                                        s1(n1.clone(), ParamValue::Integer((v - 1).clamp(lo, hi)), cx)
                                    }),
                            )
                            .child(
                                div()
                                    .w(px(40.0))
                                    .text_center()
                                    .text_xs()
                                    .font_family(theme::fonts::MONO)
                                    .text_color(color::text())
                                    .child(v.to_string()),
                            )
                            .child(
                                Button::new(SharedString::from(format!("st-opt-{id}-{name}-up")))
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::Plus))
                                    .on_click(move |_, _, cx| {
                                        set(name.clone(), ParamValue::Integer((v + 1).clamp(lo, hi)), cx)
                                    }),
                            )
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
                            .child(
                                Button::new(SharedString::from(format!("st-opt-{id}-{name}-dn")))
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::Minus))
                                    .on_click(move |_, _, cx| {
                                        s1(
                                            n1.clone(),
                                            ParamValue::Number((((v - step) * 1e6).round() / 1e6).clamp(lo, hi)),
                                            cx,
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .w(px(48.0))
                                    .text_center()
                                    .text_xs()
                                    .font_family(theme::fonts::MONO)
                                    .text_color(color::text())
                                    .child(format!("{v}")),
                            )
                            .child(
                                Button::new(SharedString::from(format!("st-opt-{id}-{name}-up")))
                                    .ghost()
                                    .xsmall()
                                    .icon(Icon::new(IconName::Plus))
                                    .on_click(move |_, _, cx| {
                                        set(
                                            name.clone(),
                                            ParamValue::Number((((v + step) * 1e6).round() / 1e6).clamp(lo, hi)),
                                            cx,
                                        )
                                    }),
                            )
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
                    div()
                        .id(SharedString::from(format!("st-opt-row-{id}-{}", spec.name)))
                        .tooltip(move |window, cx| Tooltip::new(hint.clone()).build(window, cx))
                        .child(row)
                        .into_any_element()
                });
            }
        }
        Some(col.into_any_element())
    }

    /// The analysis: which one, its op, its inputs, its options, its checks, Run.
    pub(super) fn analysis_panel(&self, plot: Option<&ViewDoc>, cx: &mut Context<Self>) -> AnyElement {
        let (analyses, selected) = {
            let vm = &self.wb.read(cx).vm;
            (vm.session.analyses.clone(), vm.selected_analysis().cloned())
        };
        let mut names: Vec<SharedString> = analyses.iter().map(|a| SharedString::from(a.title())).collect();
        names.push("+ New analysis".into());
        let at = selected.as_ref().and_then(|s| analyses.iter().position(|a| a.id == s.id));
        let (wb_sel, ids) = (self.wb.clone(), analyses.iter().map(|a| a.id).collect::<Vec<_>>());
        let which = MenuSelect::new("st-analysis", names, at, move |i, _, cx| {
            wb_sel.update(cx, |w, cx| {
                match ids.get(i) {
                    Some(id) => w.vm.selected_analysis_id = *id,
                    None => {
                        let op =
                            w.vm.selected_analysis()
                                .map(|a| a.op.clone())
                                .unwrap_or_else(|| "garnish:welch_anova".into());
                        w.vm.new_analysis(&op);
                    }
                }
                cx.notify();
            });
        });
        let head = h_flex().gap(px(4.0)).items_center().child(div().flex_1().min_w_0().child(which)).when_some(
            selected.as_ref().filter(|_| analyses.len() > 1).map(|a| a.id),
            |d, id| {
                let wb = self.wb.clone();
                d.child(
                    Button::new("st-analysis-rm")
                        .ghost()
                        .xsmall()
                        .icon(Icon::new(IconName::Delete))
                        .tooltip("Remove this analysis and its plots")
                        .on_click(move |_, _, cx| {
                            wb.update(cx, |w, cx| {
                                w.vm.remove_analysis(id);
                                cx.notify();
                            });
                        }),
                )
            },
        );
        let Some(a) = selected else {
            return v_flex()
                .w(px(286.0))
                .h_full()
                .flex_none()
                .p(px(theme::MD))
                .gap(px(theme::SM))
                .bg(color::panel())
                .border_1()
                .border_color(color::border())
                .rounded(px(theme::RADIUS_LG))
                .child(caps("ANALYSIS"))
                .child(head)
                .into_any_element();
        };
        let (suggested, checks, busy, ready) = {
            let w = self.wb.read(cx);
            (w.vm.analysis_suggestions(&a), w.vm.analysis_checks(a.id), w.busy, a.ready())
        };
        let ops = self.op_list(&a, &suggested, cx);
        let id = a.id;
        let (wb_run, wb_fig) = (self.wb.clone(), self.wb.clone());
        let plot_id = plot.map(|p| p.id);
        let checks_open = self.checks_open;
        let check_list: Vec<_> = checks;
        let pass_count = check_list.iter().filter(|c| c.pass).count();
        let total_checks = check_list.len();
        let me_chk = cx.entity().downgrade();

        let checks_section = {
            let mut sec = v_flex().w_full().pt(px(12.0)).gap(px(8.0)).border_t_1().border_color(color::border()).child(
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
                    .child(
                        Icon::new(if checks_open { IconName::ChevronDown } else { IconName::ChevronRight })
                            .xsmall()
                            .text_color(color::text_muted()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::text())
                            .child("Checked on this data"),
                    )
                    .when(total_checks > 0, |d| {
                        d.child(
                            div()
                                .text_xs()
                                .font_family(theme::fonts::MONO)
                                .text_color(if pass_count == total_checks {
                                    color::success()
                                } else {
                                    color::warning()
                                })
                                .child(format!("{pass_count}/{total_checks}")),
                        )
                    }),
            );
            if checks_open {
                for c in check_list {
                    sec = sec.child(
                        h_flex()
                            .gap(px(theme::SM))
                            .items_start()
                            .child(div().mt(px(5.0)).flex_none().size(px(7.0)).rounded_full().bg(if c.pass {
                                color::success()
                            } else {
                                color::warning()
                            }))
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(color::text())
                                            .child(format!("{} · {}", c.name, c.value)),
                                    )
                                    .child(div().text_xs().text_color(color::text_muted()).child(c.note)),
                            ),
                    );
                }
                if !ready {
                    sec = sec.child(
                        div()
                            .text_xs()
                            .text_color(color::text_muted())
                            .child("Choose variables on the right to check this data."),
                    );
                }
            }
            sec
        };

        v_flex()
            .w(px(286.0))
            .h_full()
            .flex_none()
            .min_h_0()
            .bg(color::panel())
            .border_1()
            .border_color(color::border())
            .rounded(px(theme::RADIUS_LG))
            .overflow_hidden()
            .child(
                div().id("st-left").flex_1().min_h_0().overflow_y_scroll().p(px(14.0)).child(
                    v_flex()
                        .gap(px(12.0))
                        .child(
                            v_flex()
                                .gap(px(6.0))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(color::text())
                                        .child("Analysis"),
                                )
                                .child(head),
                        )
                        .child(
                            v_flex()
                                .pt(px(12.0))
                                .gap(px(6.0))
                                .border_t_1()
                                .border_color(color::border())
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(color::text())
                                        .child("Test or model"),
                                )
                                .child(ops),
                        )
                        .child(checks_section),
                ),
            )
            .child(
                h_flex()
                    .flex_none()
                    .p(px(12.0))
                    .gap(px(theme::SM))
                    .border_t_1()
                    .border_color(color::border())
                    .child(
                        div()
                            .id("st-run")
                            .flex_1()
                            .py(px(6.0))
                            .px(px(12.0))
                            .rounded(px(theme::RADIUS_SM))
                            .bg(if !ready || busy { color::control() } else { color::accent() })
                            .text_color(if !ready || busy { color::text_muted() } else { color::on_accent() })
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex()
                            .items_center()
                            .justify_center()
                            .gap(px(5.0))
                            .when(ready && !busy, |d| {
                                d.cursor_pointer().on_click(move |_, _, cx| Workbench::run_analysis(&wb_run, id, cx))
                            })
                            .child(Icon::new(IconName::Play).xsmall())
                            .child(if busy { "Running…" } else { "Run" }),
                    )
                    .child(
                        Button::new("st-fig")
                            .outline()
                            .small()
                            .icon(Icon::new(kitchen_ui::icons::standard::FILE_IMAGE))
                            .label("Make figure")
                            .disabled(plot_id.is_none())
                            .tooltip("A figure of the selected plot, with this result")
                            .on_click(move |_, _, cx| {
                                let Some(pid) = plot_id else { return };
                                wb_fig.update(cx, |w, cx| {
                                    match w.vm.view_figure_for_paper(pid) {
                                        Ok(()) => cx.emit(WorkbenchEvent::ShowFigures),
                                        Err(e) => w.vm.error = Some(e),
                                    }
                                    cx.notify();
                                });
                            }),
                    ),
            )
            .into_any_element()
    }
}
