//! Plot-aware Data & Aesthetics section with quiet neutral column chips (no orange border overload).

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

use super::{PlotSettingsPanel, card_heading, field_row, section_box};

impl PlotSettingsPanel {
    pub(super) fn data_card(&self, view: &StatViewDoc, stats_locked: bool, cx: &mut Context<Self>) -> AnyElement {
        let vm = &self.wb.read(cx).vm;
        let id = view.id;
        let kind = view.kind;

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

        let mut card = section_box(!stats_locked).child(card_heading(if stats_locked { "Colour & palette" } else { "Data & aesthetics" }));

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

        if !stats_locked {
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
        }

        // Quiet neutral multi-column chips (hidden when stats_locked)
        if !stats_locked && kind.supports_multi_y() && !num_names.is_empty() {
            let active_cols: Vec<String> = if !view.columns.is_empty() {
                view.columns.clone()
            } else {
                view.y.clone().into_iter().collect()
            };
            let remaining: Vec<String> = num_names.iter().filter(|c| !active_cols.contains(c)).cloned().collect();

            let chips = h_flex().flex_wrap().gap(px(5.0)).children(active_cols.iter().enumerate().map(|(idx, col)| {
                let col_rm = col.clone();
                let wb_rm = self.wb.clone();
                let can_remove = active_cols.len() > 1;
                h_flex()
                    .id(SharedString::from(format!("ps-mcol-{id}-{idx}")))
                    .px(px(8.0))
                    .py(px(3.0))
                    .gap(px(5.0))
                    .items_center()
                    .rounded(px(theme::RADIUS_SM))
                    .bg(color::control())
                    .child(div().text_xs().font_family(theme::fonts::MONO).text_color(color::text()).child(col.clone()))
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
                    .gap(px(5.0))
                    .child(div().text_xs().text_color(color::text_muted()).child("Columns"))
                    .child(chips)
                    .children(add_col_control),
            );
        }

        card = card.child(field_row(
            "Colour by",
            col_select("color", all_names, view.color_by.clone(), Some("None"), Box::new(|p, v| v.color_by = p)),
        ));

        // Palette selector with live color swatches in trigger AND dropdown list!
        {
            let vm = &self.wb.read(cx).vm;
            let palettes = vm.palettes.clone();
            let active_pal = vm.active_palette().clone();
            let pal_open = self.palette_open;
            let me_tog = cx.entity().downgrade();

            let swatch_strip = |hexes: &[String]| {
                h_flex().gap(px(3.0)).items_center().children(hexes.iter().take(5).map(|h| {
                    let c = parse_hex_color(h);
                    div().w(px(9.0)).h(px(9.0)).rounded(px(3.0)).bg(c)
                }))
            };

            let trigger = h_flex()
                .id(SharedString::from(format!("ps-pal-trig-{id}")))
                .w_full()
                .px(px(9.0))
                .py(px(5.0))
                .gap(px(6.0))
                .items_center()
                .justify_between()
                .rounded(px(theme::RADIUS_SM))
                .bg(color::raised())
                .border_1()
                .border_color(color::border())
                .cursor_pointer()
                .hover(|d| d.bg(color::hover()))
                .on_click(move |_, _, cx| {
                    let _ = me_tog.update(cx, |this, cx| {
                        this.palette_open = !this.palette_open;
                        cx.notify();
                    });
                })
                .child(div().flex_1().min_w_0().truncate().text_xs().text_color(color::text()).child(active_pal.name.clone()))
                .child(swatch_strip(&active_pal.colors))
                .child(Icon::new(if pal_open { IconName::ChevronUp } else { IconName::ChevronDown }).xsmall().text_color(color::text_muted()));

            let mut pal_box = v_flex().w_full().gap(px(4.0)).child(trigger);
            if pal_open {
                let mut list = v_flex()
                    .w_full()
                    .p(px(4.0))
                    .gap(px(2.0))
                    .rounded(px(theme::RADIUS))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::border());
                for (pi, p) in palettes.iter().enumerate() {
                    let is_act = p.name == active_pal.name;
                    let name = p.name.clone();
                    let wb_p = self.wb.clone();
                    let me_p = cx.entity().downgrade();
                    list = list.child(
                        h_flex()
                            .id(SharedString::from(format!("ps-pal-opt-{id}-{pi}")))
                            .w_full()
                            .px(px(8.0))
                            .py(px(5.0))
                            .gap(px(8.0))
                            .items_center()
                            .justify_between()
                            .rounded(px(theme::RADIUS_SM))
                            .bg(if is_act { color::selection() } else { gpui::transparent_black() })
                            .cursor_pointer()
                            .hover(|d| d.bg(color::hover()))
                            .on_click(move |_, _, cx| {
                                let name = name.clone();
                                wb_p.update(cx, |w, cx| {
                                    w.vm.select_palette(name);
                                    cx.notify();
                                });
                                let _ = me_p.update(cx, |this, cx| {
                                    this.palette_open = false;
                                    cx.notify();
                                });
                            })
                            .child(div().flex_1().min_w_0().truncate().text_xs().text_color(if is_act { color::accent_mark() } else { color::text() }).child(p.name.clone()))
                            .child(swatch_strip(&p.colors)),
                    );
                }
                let wb_new = self.wb.clone();
                let me_new = cx.entity().downgrade();
                list = list.child(
                    div()
                        .id(SharedString::from(format!("ps-pal-new-{id}")))
                        .w_full()
                        .px(px(8.0))
                        .py(px(5.0))
                        .rounded(px(theme::RADIUS_SM))
                        .text_xs()
                        .text_color(color::accent_mark())
                        .cursor_pointer()
                        .hover(|d| d.bg(color::hover()))
                        .on_click(move |_, _, cx| {
                            let _ = me_new.update(cx, |this, cx| {
                                this.palette_open = false;
                                cx.notify();
                            });
                            wb_new.update(cx, |_, cx| cx.emit(crate::WorkbenchEvent::OpenPaletteCreator));
                        })
                        .child("+ Create new palette…"),
                );
                pal_box = pal_box.child(list);
            }
            card = card.child(field_row("Palette", pal_box.into_any_element()));
        }

        if !stats_locked && kind.supports_size() && !num_names.is_empty() {
            card = card.child(field_row(
                "Size by",
                col_select("size", num_names, view.size_by.clone(), Some("None"), Box::new(|p, v| v.size_by = p)),
            ));
        }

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
                    .child(div().w(px(44.0)).text_center().text_xs().font_family(theme::fonts::MONO).text_color(color::text()).child(bins.to_string()))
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

fn parse_hex_color(hex: &str) -> gpui::Hsla {
    let h = hex.trim_start_matches('#');
    if h.len() == 6
        && let Ok(v) = u32::from_str_radix(h, 16)
    {
        return gpui::rgb(v).into();
    }
    color::accent()
}
