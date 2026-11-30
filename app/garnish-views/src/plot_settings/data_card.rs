//! Plot-aware Data & Aesthetics card (X/Y/Z 3D, multi-column Y add/remove, Groups, Colour, Size, Bins, Stacked).

use garnish_viewmodels::session::{StatPlotKind, StatViewDoc};
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::MenuSelect;

use super::{PlotSettingsPanel, card_heading, field_row, m3_card};

impl PlotSettingsPanel {
    pub(super) fn data_card(&self, view: &StatViewDoc, cx: &mut Context<Self>) -> AnyElement {
        let vm = &self.wb.read(cx).vm;
        let id = view.id;
        let kind = view.kind;

        // Collect all columns & numeric columns from view_output (or active_table fallback)
        let all_cols: Vec<(String, bool)> = vm
            .view_output(id)
            .map(|o| o.columns.clone())
            .filter(|c| !c.is_empty())
            .or_else(|| {
                vm.active_table.as_ref().map(|t| {
                    t.columns
                        .iter()
                        .map(|c| (c.name.clone(), c.is_numeric))
                        .collect()
                })
            })
            .unwrap_or_default();

        let all_names: Vec<String> = all_cols.iter().map(|(n, _)| n.clone()).collect();
        let num_names: Vec<String> = all_cols.iter().filter(|(_, num)| *num).map(|(n, _)| n.clone()).collect();
        let cat_names: Vec<String> = all_cols.iter().filter(|(_, num)| !*num).map(|(n, _)| n.clone()).collect();

        let mut card = m3_card().child(card_heading("Data & aesthetics"));

        let col_select = |key: &'static str,
                          pool: Vec<String>,
                          current: Option<String>,
                          none_label: Option<&'static str>,
                          on_pick: Box<dyn Fn(Option<String>, &mut StatViewDoc) + 'static>|
         -> AnyElement {
            let mut labels: Vec<SharedString> = Vec::new();
            if let Some(nl) = none_label {
                labels.push(nl.into());
            }
            labels.extend(pool.iter().cloned().map(SharedString::from));
            let offset = usize::from(none_label.is_some());
            let at = current
                .as_ref()
                .and_then(|c| pool.iter().position(|p| p == c))
                .map(|i| i + offset)
                .or(none_label.map(|_| 0));
            let wb = self.wb.clone();
            MenuSelect::new(SharedString::from(format!("ps-{key}-{id}")), labels, at, move |i, _, cx| {
                let pick = if offset > 0 && i == 0 {
                    None
                } else {
                    pool.get(i.saturating_sub(offset)).cloned()
                };
                wb.update(cx, |w, cx| {
                    w.vm.edit_view(id, |v| on_pick(pick.clone(), v));
                    cx.notify();
                });
            })
            .placeholder("Choose column")
            .into_any_element()
        };

        // ── Numeric X / Y / optional Z (3D) for Scatter, Bubble, ConnectedScatter, Density2d, Evolution ──
        if kind.numeric_x() {
            let x_pool = if num_names.is_empty() { all_names.clone() } else { num_names.clone() };
            card = card.child(field_row(
                "X axis",
                col_select("x", x_pool.clone(), view.x.clone(), None, Box::new(|p, v| v.x = p)),
            ));
            card = card.child(field_row(
                "Y axis",
                col_select("y", x_pool.clone(), view.y.clone(), None, Box::new(|p, v| v.y = p)),
            ));
            if kind.supports_z() {
                card = card.child(field_row(
                    "Z axis (3D)",
                    col_select("z", x_pool, view.z.clone(), Some("None (2D)"), Box::new(|p, v| v.z = p)),
                ));
            }
        } else {
            let y_pool = if num_names.is_empty() { all_names.clone() } else { num_names.clone() };
            card = card.child(field_row(
                "Values (Y)",
                col_select("y", y_pool, view.y.clone(), None, Box::new(|p, v| v.y = p)),
            ));

            if kind.by_groups() {
                let g_pool = if cat_names.is_empty() { all_names.clone() } else { cat_names.clone() };
                card = card.child(field_row(
                    "Groups",
                    col_select("grp", g_pool, view.groups.clone(), Some("None"), Box::new(|p, v| v.groups = p)),
                ));
            }
        }

        // ── Multi-column Y add/remove ──
        if kind.supports_multi_y() && !num_names.is_empty() {
            let active_cols: Vec<String> = if !view.columns.is_empty() {
                view.columns.clone()
            } else {
                view.y.clone().into_iter().collect()
            };
            let remaining: Vec<String> = num_names.iter().filter(|c| !active_cols.contains(c)).cloned().collect();

            let chips = h_flex().flex_wrap().gap(px(4.0)).children(active_cols.iter().enumerate().map(|(idx, col)| {
                let col_rm = col.clone();
                let wb_rm = self.wb.clone();
                let can_remove = active_cols.len() > 1;
                h_flex()
                    .id(SharedString::from(format!("ps-mcol-{id}-{idx}")))
                    .px(px(7.0))
                    .py(px(3.0))
                    .gap(px(4.0))
                    .items_center()
                    .rounded(px(theme::RADIUS_SM))
                    .bg(color::selection())
                    .border_1()
                    .border_color(color::accent())
                    .child(div().text_xs().text_color(color::text()).child(col.clone()))
                    .when(can_remove, |d| {
                        d.child(
                            div()
                                .id(SharedString::from(format!("ps-mcol-rm-{id}-{idx}")))
                                .cursor_pointer()
                                .text_color(color::text_muted())
                                .hover(|h| h.text_color(color::danger()))
                                .on_click(move |_, _, cx| {
                                    let col_rm = col_rm.clone();
                                    wb_rm.update(cx, |w, cx| {
                                        w.vm.edit_view(id, move |v| {
                                            v.columns.retain(|c| c != &col_rm);
                                            if v.y.as_deref() == Some(col_rm.as_str()) {
                                                v.y = v.columns.first().cloned();
                                            }
                                        });
                                        cx.notify();
                                    });
                                })
                                .child(Icon::new(IconName::Close).xsmall()),
                        )
                    })
            }));

            let add_col_control = if !remaining.is_empty() {
                let mut labels: Vec<SharedString> = vec!["+ Add column…".into()];
                labels.extend(remaining.iter().cloned().map(SharedString::from));
                let wb_add = self.wb.clone();
                Some(
                    MenuSelect::new(SharedString::from(format!("ps-addcol-{id}")), labels, Some(0), move |i, _, cx| {
                        if i == 0 {
                            return;
                        }
                        if let Some(pick) = remaining.get(i - 1).cloned() {
                            wb_add.update(cx, |w, cx| {
                                w.vm.edit_view(id, move |v| {
                                    if v.columns.is_empty()
                                        && let Some(y0) = v.y.clone()
                                    {
                                        v.columns.push(y0);
                                    }
                                    if !v.columns.contains(&pick) {
                                        v.columns.push(pick);
                                    }
                                });
                                cx.notify();
                            });
                        }
                    })
                    .into_any_element(),
                )
            } else {
                None
            };

            card = card.child(
                v_flex()
                    .w_full()
                    .gap(px(6.0))
                    .child(div().text_xs().text_color(color::text_muted()).child("Columns"))
                    .child(chips)
                    .children(add_col_control),
            );
        }

        // ── Colour by (available on every plot) ──
        card = card.child(field_row(
            "Colour by",
            col_select("color", all_names, view.color_by.clone(), Some("None"), Box::new(|p, v| v.color_by = p)),
        ));

        // ── Size by ──
        if kind.supports_size() && !num_names.is_empty() {
            card = card.child(field_row(
                "Size by",
                col_select("size", num_names, view.size_by.clone(), Some("None"), Box::new(|p, v| v.size_by = p)),
            ));
        }

        // ── Bins stepper (Histogram, Density2d) ──
        if matches!(kind, StatPlotKind::Histogram | StatPlotKind::Density2d) {
            let bins = view.bins;
            let (wb_dn, wb_up) = (self.wb.clone(), self.wb.clone());
            card = card.child(field_row(
                "Bins",
                h_flex()
                    .gap(px(4.0))
                    .items_center()
                    .child(
                        Button::new(SharedString::from(format!("ps-bins-dn-{id}")))
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Minus))
                            .on_click(move |_, _, cx| {
                                wb_dn.update(cx, |w, cx| {
                                    w.vm.edit_view(id, |v| v.bins = v.bins.saturating_sub(5).clamp(5, 100));
                                    cx.notify();
                                });
                            }),
                    )
                    .child(
                        div()
                            .w(px(44.0))
                            .text_center()
                            .text_xs()
                            .font_family(theme::fonts::MONO)
                            .text_color(color::text())
                            .child(bins.to_string()),
                    )
                    .child(
                        Button::new(SharedString::from(format!("ps-bins-up-{id}")))
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Plus))
                            .on_click(move |_, _, cx| {
                                wb_up.update(cx, |w, cx| {
                                    w.vm.edit_view(id, |v| v.bins = (v.bins + 5).clamp(5, 100));
                                    cx.notify();
                                });
                            }),
                    )
                    .into_any_element(),
            ));
        }

        // ── Stacked toggle (GroupedStackedBar) ──
        if kind == StatPlotKind::GroupedStackedBar {
            let wb_stk = self.wb.clone();
            card = card.child(
                Checkbox::new(SharedString::from(format!("ps-stacked-{id}")))
                    .checked(view.stacked)
                    .label("Stack bars")
                    .on_click(move |v: &bool, _, cx| {
                        let v = *v;
                        wb_stk.update(cx, |w, cx| {
                            w.vm.edit_view(id, move |d| d.stacked = v);
                            cx.notify();
                        });
                    }),
            );
        }

        card.into_any_element()
    }
}
