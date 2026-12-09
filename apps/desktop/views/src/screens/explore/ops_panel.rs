//! Non-destructive curation ops pipeline panel for Explore.

use garnish_app_viewmodels::{ArithOp, CurationOpKind, CurationStep, CurationStepReport, FilterCmp, LoadedTable};
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::MenuSelect;

use super::ExploreWorkspace;
use crate::{muted, section_label};

impl ExploreWorkspace {
    /// Values a filter on `column` starts with, as the runtime answered them; asked the first
    /// time (off the UI thread), "0" until then.
    fn sample_filter_values(&self, column: &str, cx: &mut Context<Self>) -> Vec<String> {
        let vals = self.wb.read(cx).vm.samples(column).to_vec();
        if !vals.is_empty() {
            return vals;
        }
        let (wb, column) = (self.wb.clone(), column.to_string());
        cx.defer(move |cx| {
            wb.update(cx, |w, cx| {
                w.vm.ask_samples(&column);
                cx.notify();
            })
        });
        vec!["0".into()]
    }

    pub(super) fn render_ops_panel(
        &self,
        displayed: &LoadedTable,
        raw_rows: usize,
        steps: &[CurationStep],
        reports: &[CurationStepReport],
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let all_col_names: Vec<String> = displayed.columns.iter().map(|c| c.name.clone()).collect();
        let num_col_names: Vec<String> =
            displayed.columns.iter().filter(|c| c.is_numeric).map(|c| c.name.clone()).collect();
        let first_col = all_col_names.first().cloned().unwrap_or_else(|| "species".into());
        let first_num = num_col_names.first().cloned().unwrap_or_else(|| first_col.clone());
        let second_num = num_col_names.get(1).cloned().unwrap_or_else(|| first_num.clone());

        let mut ops_list = v_flex().gap(px(6.0));
        for (idx, step) in steps.iter().enumerate() {
            let sid = step.id;
            let is_sel = self.selected_op_id == Some(sid);
            let delta = reports.iter().find(|r| r.id == sid).map(|r| r.delta_badge()).unwrap_or_default();
            let wb_tog = self.wb.clone();
            let wb_up = self.wb.clone();
            let wb_dn = self.wb.clone();
            let wb_rm = self.wb.clone();
            let me_sel = cx.entity().clone();

            let mut card = v_flex()
                .bg(color::raised())
                .border_1()
                .border_color(if is_sel { color::accent() } else { color::border() })
                .rounded(px(theme::RADIUS))
                .overflow_hidden()
                .child(
                    h_flex()
                        .id(SharedString::from(format!("exp-op-hd-{sid}")))
                        .px(px(8.0))
                        .py(px(6.0))
                        .gap(px(6.0))
                        .items_center()
                        .cursor_pointer()
                        .on_click(move |_, _, cx| {
                            me_sel.update(cx, |m, cx| {
                                m.selected_op_id = if m.selected_op_id == Some(sid) { None } else { Some(sid) };
                                cx.notify();
                            });
                        })
                        .child(
                            Checkbox::new(SharedString::from(format!("exp-op-chk-{sid}")))
                                .checked(step.enabled)
                                .on_click(move |_, _, cx| {
                                    wb_tog.update(cx, |w, cx| {
                                        w.vm.toggle_curation_step(sid);
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            div()
                                .font_family(theme::fonts::MONO)
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if step.enabled { color::text() } else { color::text_muted() })
                                .child(step.op_name()),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(color::text_muted())
                                .child(step.summary()),
                        )
                        .child(
                            div()
                                .px(px(5.0))
                                .py(px(1.0))
                                .rounded(px(4.0))
                                .bg(color::control())
                                .font_family(theme::fonts::MONO)
                                .text_xs()
                                .text_color(color::accent_mark())
                                .child(delta),
                        )
                        .child(
                            Button::new(SharedString::from(format!("exp-op-up-{sid}")))
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::ChevronUp).xsmall())
                                .on_click(move |_, _, cx| {
                                    wb_up.update(cx, |w, cx| {
                                        w.vm.move_curation_step(idx, -1);
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("exp-op-dn-{sid}")))
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::ChevronDown).xsmall())
                                .on_click(move |_, _, cx| {
                                    wb_dn.update(cx, |w, cx| {
                                        w.vm.move_curation_step(idx, 1);
                                        cx.notify();
                                    });
                                }),
                        )
                        .child(
                            Button::new(SharedString::from(format!("exp-op-rm-{sid}")))
                                .ghost()
                                .xsmall()
                                .icon(Icon::new(IconName::Trash).xsmall())
                                .on_click(move |_, _, cx| {
                                    wb_rm.update(cx, |w, cx| {
                                        w.vm.remove_curation_step(sid);
                                        cx.notify();
                                    });
                                }),
                        ),
                );

            if is_sel {
                let mut pbox =
                    v_flex().p(px(8.0)).gap(px(6.0)).bg(color::canvas()).border_t_1().border_color(color::border());

                match &step.kind {
                    CurationOpKind::DropNulls { column } | CurationOpKind::FillNullMedian { column } => {
                        let is_fill = matches!(step.kind, CurationOpKind::FillNullMedian { .. });
                        let mut opts = vec![SharedString::from("All columns")];
                        opts.extend(all_col_names.iter().cloned().map(SharedString::from));
                        let sel_idx = column
                            .as_deref()
                            .and_then(|c| all_col_names.iter().position(|n| n == c).map(|i| i + 1))
                            .unwrap_or(0);
                        let opts_c = all_col_names.clone();
                        let wb_u = self.wb.clone();
                        pbox = pbox.child(h_flex().gap(px(8.0)).items_center().child(muted("Column")).child(
                            MenuSelect::new(
                                SharedString::from(format!("exp-p-col-{sid}")),
                                opts,
                                Some(sel_idx),
                                move |i, _, cx| {
                                    let col = if i == 0 { None } else { opts_c.get(i - 1).cloned() };
                                    let kind = if is_fill {
                                        CurationOpKind::FillNullMedian { column: col }
                                    } else {
                                        CurationOpKind::DropNulls { column: col }
                                    };
                                    wb_u.update(cx, |w, cx| {
                                        w.vm.update_curation_step(sid, kind);
                                        cx.notify();
                                    });
                                },
                            ),
                        ));
                    }
                    CurationOpKind::Filter { column, cmp, value } => {
                        let cols_ss: Vec<SharedString> =
                            all_col_names.iter().cloned().map(SharedString::from).collect();
                        let c_idx = all_col_names.iter().position(|n| n == column).unwrap_or(0);
                        let cmp_ss: Vec<SharedString> =
                            FilterCmp::ALL.iter().map(|c| SharedString::from(c.symbol())).collect();
                        let cmp_idx = FilterCmp::ALL.iter().position(|c| c == cmp).unwrap_or(0);
                        let mut vals = self.sample_filter_values(column, cx);
                        if !vals.contains(value) {
                            vals.insert(0, value.clone());
                        }
                        let vals_ss: Vec<SharedString> = vals.iter().cloned().map(SharedString::from).collect();
                        let v_idx = vals.iter().position(|v| v == value).unwrap_or(0);

                        let wb_c = self.wb.clone();
                        let wb_o = self.wb.clone();
                        let wb_v = self.wb.clone();
                        let all_c = all_col_names.clone();
                        let cmp_cur = *cmp;
                        let val_cur1 = value.clone();
                        let val_cur2 = value.clone();
                        let col_cur1 = column.clone();
                        let col_cur2 = column.clone();
                        let vals_c = vals.clone();

                        pbox = pbox
                            .child(h_flex().gap(px(6.0)).items_center().child(muted("Column")).child(MenuSelect::new(
                                SharedString::from(format!("exp-f-col-{sid}")),
                                cols_ss,
                                Some(c_idx),
                                move |i, _, cx| {
                                    if let Some(c) = all_c.get(i).cloned() {
                                        wb_c.update(cx, |w, cx| {
                                            w.vm.update_curation_step(
                                                sid,
                                                CurationOpKind::Filter {
                                                    column: c,
                                                    cmp: cmp_cur,
                                                    value: val_cur1.clone(),
                                                },
                                            );
                                            cx.notify();
                                        });
                                    }
                                },
                            )))
                            .child(
                                h_flex()
                                    .gap(px(6.0))
                                    .items_center()
                                    .child(muted("Rule"))
                                    .child(MenuSelect::new(
                                        SharedString::from(format!("exp-f-op-{sid}")),
                                        cmp_ss,
                                        Some(cmp_idx),
                                        move |i, _, cx| {
                                            if let Some(&op) = FilterCmp::ALL.get(i) {
                                                wb_o.update(cx, |w, cx| {
                                                    w.vm.update_curation_step(
                                                        sid,
                                                        CurationOpKind::Filter {
                                                            column: col_cur1.clone(),
                                                            cmp: op,
                                                            value: val_cur2.clone(),
                                                        },
                                                    );
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    ))
                                    .child(MenuSelect::new(
                                        SharedString::from(format!("exp-f-val-{sid}")),
                                        vals_ss,
                                        Some(v_idx),
                                        move |i, _, cx| {
                                            if let Some(v) = vals_c.get(i).cloned() {
                                                wb_v.update(cx, |w, cx| {
                                                    w.vm.update_curation_step(
                                                        sid,
                                                        CurationOpKind::Filter {
                                                            column: col_cur2.clone(),
                                                            cmp: cmp_cur,
                                                            value: v,
                                                        },
                                                    );
                                                    cx.notify();
                                                });
                                            }
                                        },
                                    )),
                            );
                    }
                    CurationOpKind::Sort { column, descending } => {
                        let cols_ss: Vec<SharedString> =
                            all_col_names.iter().cloned().map(SharedString::from).collect();
                        let c_idx = all_col_names.iter().position(|n| n == column).unwrap_or(0);
                        let dirs = vec![SharedString::from("Ascending"), SharedString::from("Descending")];
                        let d_idx = if *descending { 1 } else { 0 };
                        let all_c = all_col_names.clone();
                        let desc_cur = *descending;
                        let col_cur = column.clone();
                        let wb_c = self.wb.clone();
                        let wb_d = self.wb.clone();
                        pbox = pbox.child(
                            h_flex()
                                .gap(px(6.0))
                                .items_center()
                                .child(MenuSelect::new(
                                    SharedString::from(format!("exp-s-col-{sid}")),
                                    cols_ss,
                                    Some(c_idx),
                                    move |i, _, cx| {
                                        if let Some(c) = all_c.get(i).cloned() {
                                            wb_c.update(cx, |w, cx| {
                                                w.vm.update_curation_step(
                                                    sid,
                                                    CurationOpKind::Sort { column: c, descending: desc_cur },
                                                );
                                                cx.notify();
                                            });
                                        }
                                    },
                                ))
                                .child(MenuSelect::new(
                                    SharedString::from(format!("exp-s-dir-{sid}")),
                                    dirs,
                                    Some(d_idx),
                                    move |i, _, cx| {
                                        wb_d.update(cx, |w, cx| {
                                            w.vm.update_curation_step(
                                                sid,
                                                CurationOpKind::Sort { column: col_cur.clone(), descending: i == 1 },
                                            );
                                            cx.notify();
                                        });
                                    },
                                )),
                        );
                    }
                    CurationOpKind::Mutate { name, left, arith, right } => {
                        let nums_ss: Vec<SharedString> =
                            num_col_names.iter().cloned().map(SharedString::from).collect();
                        let l_idx = num_col_names.iter().position(|n| n == left).unwrap_or(0);
                        let r_idx = num_col_names.iter().position(|n| n == right).unwrap_or(0);
                        let a_ss: Vec<SharedString> =
                            ArithOp::ALL.iter().map(|a| SharedString::from(a.symbol())).collect();
                        let a_idx = ArithOp::ALL.iter().position(|a| a == arith).unwrap_or(0);
                        let n1 = num_col_names.clone();
                        let n2 = num_col_names.clone();
                        let nm1 = name.clone();
                        let nm2 = name.clone();
                        let nm3 = name.clone();
                        let l_cur = left.clone();
                        let l_cur2 = left.clone();
                        let r_cur = right.clone();
                        let r_cur2 = right.clone();
                        let a_cur = *arith;
                        let wb_l = self.wb.clone();
                        let wb_a = self.wb.clone();
                        let wb_r = self.wb.clone();
                        pbox = pbox.child(
                            h_flex()
                                .gap(px(4.0))
                                .items_center()
                                .child(MenuSelect::new(
                                    SharedString::from(format!("exp-m-l-{sid}")),
                                    nums_ss.clone(),
                                    Some(l_idx),
                                    move |i, _, cx| {
                                        if let Some(c) = n1.get(i).cloned() {
                                            wb_l.update(cx, |w, cx| {
                                                w.vm.update_curation_step(
                                                    sid,
                                                    CurationOpKind::Mutate {
                                                        name: nm1.clone(),
                                                        left: c,
                                                        arith: a_cur,
                                                        right: r_cur.clone(),
                                                    },
                                                );
                                                cx.notify();
                                            });
                                        }
                                    },
                                ))
                                .child(MenuSelect::new(
                                    SharedString::from(format!("exp-m-a-{sid}")),
                                    a_ss,
                                    Some(a_idx),
                                    move |i, _, cx| {
                                        if let Some(&op) = ArithOp::ALL.get(i) {
                                            wb_a.update(cx, |w, cx| {
                                                w.vm.update_curation_step(
                                                    sid,
                                                    CurationOpKind::Mutate {
                                                        name: nm2.clone(),
                                                        left: l_cur.clone(),
                                                        arith: op,
                                                        right: r_cur2.clone(),
                                                    },
                                                );
                                                cx.notify();
                                            });
                                        }
                                    },
                                ))
                                .child(MenuSelect::new(
                                    SharedString::from(format!("exp-m-r-{sid}")),
                                    nums_ss,
                                    Some(r_idx),
                                    move |i, _, cx| {
                                        if let Some(c) = n2.get(i).cloned() {
                                            wb_r.update(cx, |w, cx| {
                                                w.vm.update_curation_step(
                                                    sid,
                                                    CurationOpKind::Mutate {
                                                        name: nm3.clone(),
                                                        left: l_cur2.clone(),
                                                        arith: a_cur,
                                                        right: c,
                                                    },
                                                );
                                                cx.notify();
                                            });
                                        }
                                    },
                                )),
                        );
                    }
                    CurationOpKind::ZScore { column, .. } => {
                        let nums_ss: Vec<SharedString> =
                            num_col_names.iter().cloned().map(SharedString::from).collect();
                        let c_idx = num_col_names.iter().position(|n| n == column).unwrap_or(0);
                        let n1 = num_col_names.clone();
                        let wb_z = self.wb.clone();
                        pbox = pbox.child(h_flex().gap(px(6.0)).items_center().child(muted("Column")).child(
                            MenuSelect::new(
                                SharedString::from(format!("exp-z-col-{sid}")),
                                nums_ss,
                                Some(c_idx),
                                move |i, _, cx| {
                                    if let Some(c) = n1.get(i).cloned() {
                                        let alias = format!("{c}_z");
                                        wb_z.update(cx, |w, cx| {
                                            w.vm.update_curation_step(sid, CurationOpKind::ZScore { column: c, alias });
                                            cx.notify();
                                        });
                                    }
                                },
                            ),
                        ));
                    }
                    // Made in code and summarised, not edited here (a SQL step's editor is kitchen's
                    // table-code view)
                    CurationOpKind::GroupBy { .. } | CurationOpKind::Sql { .. } => {
                        pbox = pbox.child(muted(step.summary()))
                    }
                }
                card = card.child(pbox);
            }

            ops_list = ops_list.child(card);
        }

        let me_add = cx.entity().clone();
        let add_menu = if self.show_add_menu {
            let def_flt_val =
                self.sample_filter_values(&first_col, cx).into_iter().next().unwrap_or_else(|| "0".into());
            let add_item = |id: &'static str, name: &'static str, desc: &'static str, kind: CurationOpKind| {
                let wb_a = self.wb.clone();
                let me_a = cx.entity().clone();
                v_flex()
                    .id(id)
                    .flex_1()
                    .p(px(7.0))
                    .gap(px(2.0))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS))
                    .cursor_pointer()
                    .on_click(move |_, _, cx| {
                        let new_id = wb_a.update(cx, |w, cx| {
                            let id = w.vm.add_curation_step(kind.clone());
                            cx.notify();
                            id
                        });
                        me_a.update(cx, |m, cx| {
                            m.selected_op_id = Some(new_id);
                            m.show_add_menu = false;
                            cx.notify();
                        });
                    })
                    .child(
                        div()
                            .font_family(theme::fonts::MONO)
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::text())
                            .child(name),
                    )
                    .child(muted(desc))
            };

            Some(
                v_flex()
                    .p(px(8.0))
                    .gap(px(6.0))
                    .bg(color::canvas())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS))
                    .child(section_label("CLEAN"))
                    .child(
                        h_flex()
                            .gap(px(6.0))
                            .child(add_item(
                                "exp-add-dn",
                                "drop_nulls",
                                "Remove NaN/null rows",
                                CurationOpKind::DropNulls { column: None },
                            ))
                            .child(add_item(
                                "exp-add-fn",
                                "fill_null",
                                "Impute median",
                                CurationOpKind::FillNullMedian { column: None },
                            )),
                    )
                    .child(section_label("FILTER & ORDER"))
                    .child(
                        h_flex()
                            .gap(px(6.0))
                            .child(add_item(
                                "exp-add-flt",
                                "filter",
                                "Keep matching rows",
                                CurationOpKind::Filter {
                                    column: first_col.clone(),
                                    cmp: FilterCmp::Ne,
                                    value: def_flt_val,
                                },
                            ))
                            .child(add_item(
                                "exp-add-srt",
                                "sort",
                                "Order by column",
                                CurationOpKind::Sort { column: first_num.clone(), descending: true },
                            )),
                    )
                    .child(section_label("TRANSFORM"))
                    .child(
                        h_flex()
                            .gap(px(6.0))
                            .child(add_item(
                                "exp-add-mut",
                                "with_columns",
                                "Derived ratio/expr",
                                CurationOpKind::Mutate {
                                    name: "derived_ratio".into(),
                                    left: first_num.clone(),
                                    arith: ArithOp::Div,
                                    right: second_num,
                                },
                            ))
                            .child(add_item(
                                "exp-add-zsc",
                                "zscore",
                                "Standardize column",
                                CurationOpKind::ZScore { column: first_num.clone(), alias: format!("{first_num}_z") },
                            )),
                    ),
            )
        } else {
            None
        };

        v_flex()
            .id("exp-ops-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .p(px(10.0))
            .gap(px(8.0))
            .child(
                h_flex()
                    .p(px(8.0))
                    .justify_between()
                    .bg(color::canvas())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::text())
                            .child(format!("source · {}", displayed.name)),
                    )
                    .child(muted(format!("immutable · {raw_rows} rows"))),
            )
            .child(ops_list)
            .child(
                Button::new("exp-add-op-btn")
                    .outline()
                    .small()
                    .icon(Icon::new(IconName::Plus).xsmall())
                    .label("Add a step")
                    .on_click(move |_, _, cx| {
                        me_add.update(cx, |m, cx| {
                            m.show_add_menu = !m.show_add_menu;
                            cx.notify();
                        });
                    }),
            )
            .children(add_menu)
            .into_any_element()
    }
}
