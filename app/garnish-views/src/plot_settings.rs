//! Shared Material 3 Expressive right-side Plot Settings panel for both Explore and Statistics.
//!
//! Uses progressive disclosure across four distinct tonal surface cards:
//! 1. **Plot Type**: R Graph Gallery family chips + vector icon grid (5–7 plots per family).
//! 2. **Data & Aesthetics**: Plot-aware column controls — multi-column Y add/remove for
//!    Box/Violin/Beeswarm/Bar/Radar/Parallel/Heatmap/Correlogram, `X`/`Y`/optional `Z (3D)` for
//!    Scatter/Bubble, `Size by`, `Colour by`, `Groups`, `Bins`, and `Stacked`.
//! 3. **Overlays** (collapsible): `Mean ± 95% CI`, `Every point`.
//! 4. **Appearance** (collapsible, closed by default): Background, Grid/Axes/Legend, Number format,
//!    Ticks, Decimals, Text size, Point size — using Paprika tonal segmented controls.

use garnish_viewmodels::session::{PlotGroup, StatPlotKind, StatViewDoc};
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::tooltip::Tooltip;
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::MenuSelect;

use crate::{SharedVm, plot_icons};

/// Material 3 Expressive Plot Settings panel for the currently selected plot view.
pub struct PlotSettingsPanel {
    wb: SharedVm,
    /// Active family tab in the Plot Type gallery (auto-synced when switching views).
    active_group: PlotGroup,
    /// Last selected view ID (to sync `active_group` when user selects another plot card).
    last_view_id: usize,
    /// Progressive disclosure: Overlays card open state.
    overlays_open: bool,
    /// Progressive disclosure: Appearance card open state (collapsed by default).
    appearance_open: bool,
    _sub: Subscription,
}

impl PlotSettingsPanel {
    pub fn new(wb: SharedVm, cx: &mut Context<Self>) -> Self {
        let (last_view_id, active_group) = {
            let vm = &wb.read(cx).vm;
            match vm.selected_view() {
                Some(v) => (v.id, v.kind.group()),
                None => (0, PlotGroup::Distribution),
            }
        };
        let sub = cx.observe(&wb, |this, wb, cx| {
            if let Some(v) = wb.read(cx).vm.selected_view()
                && v.id != this.last_view_id
            {
                this.last_view_id = v.id;
                this.active_group = v.kind.group();
            }
            cx.notify();
        });
        Self {
            wb,
            active_group,
            last_view_id,
            overlays_open: true,
            appearance_open: false,
            _sub: sub,
        }
    }
}

/// Material 3 Expressive tonal surface card.
fn m3_card() -> gpui::Div {
    v_flex()
        .w_full()
        .p(px(12.0))
        .gap(px(10.0))
        .bg(color::raised())
        .border_1()
        .border_color(color::border())
        .rounded(px(theme::RADIUS_LG))
}

/// Material 3 Expressive section title inside a card.
fn card_heading(title: &'static str) -> gpui::Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color::text())
        .child(title)
}

/// Paprika tonal segmented pill (replaces harsh solid white `Button::primary()`).
fn tonal_pill(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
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

/// Label + control row with clean alignment.
fn field_row(label: &'static str, control: AnyElement) -> gpui::Div {
    h_flex()
        .w_full()
        .gap(px(theme::SM))
        .items_center()
        .child(
            div()
                .flex_none()
                .w(px(74.0))
                .truncate()
                .text_xs()
                .text_color(color::text_muted())
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(control))
}

/// Collapsible card header row.
fn collapsible_header(
    id: &'static str,
    title: &'static str,
    subtitle: Option<&'static str>,
    open: bool,
    on_toggle: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    h_flex()
        .id(id)
        .w_full()
        .gap(px(6.0))
        .items_center()
        .cursor_pointer()
        .on_click(move |_, window, cx| on_toggle(window, cx))
        .child(
            Icon::new(if open { IconName::ChevronDown } else { IconName::ChevronRight })
                .xsmall()
                .text_color(color::text_muted()),
        )
        .child(card_heading(title))
        .when_some(subtitle, |d, sub| {
            d.child(
                div()
                    .flex_1()
                    .text_right()
                    .text_xs()
                    .text_color(color::text_muted())
                    .child(sub),
            )
        })
}

impl PlotSettingsPanel {
    fn plot_type_card(&self, view: &StatViewDoc, cx: &mut Context<Self>) -> AnyElement {
        let id = view.id;
        let current_kind = view.kind;
        let active_group = self.active_group;

        // 1. Family selector chips (6 R Graph Gallery families)
        let family_chips = h_flex().flex_wrap().gap(px(4.0)).children(PlotGroup::ALL.into_iter().map(|group| {
            let active = group == active_group;
            let me = cx.entity().downgrade();
            tonal_pill(
                format!("ps-fam-{id}-{}", group.label()),
                group.label(),
                active,
                move |_, cx| {
                    let _ = me.update(cx, |this, cx| {
                        this.active_group = group;
                        cx.notify();
                    });
                },
            )
        }));

        // 2. Crisp vector icon grid for the 5–7 plots in the active family
        let plots = active_group.plots();
        let grid = h_flex().flex_wrap().gap(px(6.0)).children(plots.into_iter().map(|kind| {
            let active = kind == current_kind;
            let wb = self.wb.clone();
            let fg = if active { color::accent_mark() } else { color::text_muted() };
            let hint = kind.hint();
            v_flex()
                .id(SharedString::from(format!("ps-kind-{id}-{}", kind.label())))
                .w(px(78.0))
                .px(px(6.0))
                .py(px(8.0))
                .gap(px(5.0))
                .items_center()
                .justify_center()
                .rounded(px(theme::RADIUS))
                .border_1()
                .border_color(if active { color::accent() } else { color::border() })
                .bg(if active { color::selection() } else { color::canvas() })
                .cursor_pointer()
                .hover(|d| d.bg(color::hover()))
                .tooltip(move |window, cx| Tooltip::new(hint).build(window, cx))
                .on_click(move |_, _, cx| {
                    wb.update(cx, |w, cx| {
                        w.vm.edit_view(id, move |v| {
                            v.kind = kind;
                            if kind.numeric_x() && v.x.is_none() {
                                v.x = v.columns.iter().find(|c| Some(*c) != v.y.as_ref()).cloned();
                            }
                        });
                        cx.notify();
                    });
                })
                .child(plot_icons::glyph(kind, 22.0, fg))
                .child(
                    div()
                        .w_full()
                        .text_center()
                        .truncate()
                        .text_xs()
                        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                        .text_color(if active { color::text() } else { color::text_muted() })
                        .child(kind.label()),
                )
        }));

        m3_card()
            .child(
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(card_heading("Plot type"))
                    .child(
                        div()
                            .px(px(6.0))
                            .py(px(2.0))
                            .rounded(px(theme::RADIUS_SM))
                            .bg(color::selection())
                            .text_xs()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color::accent_mark())
                            .child(current_kind.label()),
                    ),
            )
            .child(family_chips)
            .child(grid)
            .into_any_element()
    }

    fn data_card(&self, view: &StatViewDoc, cx: &mut Context<Self>) -> AnyElement {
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
                        .map(|c| (c.name.clone(), c.numeric))
                        .collect()
                })
            })
            .unwrap_or_default();

        let all_names: Vec<String> = all_cols.iter().map(|(n, _)| n.clone()).collect();
        let num_names: Vec<String> = all_cols.iter().filter(|(_, num)| *num).map(|(n, _)| n.clone()).collect();
        let cat_names: Vec<String> = all_cols.iter().filter(|(_, num)| !*num).map(|(n, _)| n.clone()).collect();

        let mut card = m3_card().child(card_heading("Data & aesthetics"));

        // Helper closure to build optional or required column dropdowns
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
            // ── Primary Y / Measure column ──
            let y_pool = if num_names.is_empty() { all_names.clone() } else { num_names.clone() };
            card = card.child(field_row(
                "Values (Y)",
                col_select("y", y_pool, view.y.clone(), None, Box::new(|p, v| v.y = p)),
            ));

            // ── Grouping column (for grouped plots) ──
            if kind.by_groups() {
                let g_pool = if cat_names.is_empty() { all_names.clone() } else { cat_names.clone() };
                card = card.child(field_row(
                    "Groups",
                    col_select("grp", g_pool, view.groups.clone(), Some("None"), Box::new(|p, v| v.groups = p)),
                ));
            }
        }

        // ── Multi-column Y add/remove (Box, Violin, Beeswarm, Bar, Radar, Parallel, Heatmap, Correlogram, etc.) ──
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
            col_select("color", all_names.clone(), view.color_by.clone(), Some("None"), Box::new(|p, v| v.color_by = p)),
        ));

        // ── Size by (Bubble, Scatter, Wordcloud, Treemap, CircularPacking) ──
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

    fn overlays_card(&self, view: &StatViewDoc, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !view.kind.supports_ci() && !view.kind.by_groups() {
            return None;
        }
        let id = view.id;
        let open = self.overlays_open;
        let me = cx.entity().downgrade();

        let header = collapsible_header("ps-ov-hdr", "Overlays", None, open, move |_, cx| {
            let _ = me.update(cx, |this, cx| {
                this.overlays_open = !this.overlays_open;
                cx.notify();
            });
        });

        let mut card = m3_card().child(header);
        if open {
            let (wb_ci, wb_pts) = (self.wb.clone(), self.wb.clone());
            let mut row = h_flex().flex_wrap().gap(px(theme::MD));
            if view.kind.supports_ci() {
                row = row.child(
                    Checkbox::new(SharedString::from(format!("ps-ci-{id}")))
                        .checked(view.show_ci)
                        .label("Mean ± 95% CI")
                        .on_click(move |v: &bool, _, cx| {
                            let v = *v;
                            wb_ci.update(cx, |w, cx| {
                                w.vm.edit_view(id, move |d| d.show_ci = v);
                                cx.notify();
                            });
                        }),
                );
            }
            if view.kind.by_groups() {
                row = row.child(
                    Checkbox::new(SharedString::from(format!("ps-pts-{id}")))
                        .checked(view.show_points)
                        .label("Every point")
                        .on_click(move |v: &bool, _, cx| {
                            let v = *v;
                            wb_pts.update(cx, |w, cx| {
                                w.vm.edit_view(id, move |d| d.show_points = v);
                                cx.notify();
                            });
                        }),
                );
            }
            card = card.child(row);
        }

        Some(card.into_any_element())
    }

    fn appearance_card(&self, view: &StatViewDoc, cx: &mut Context<Self>) -> AnyElement {
        let id = view.id;
        let open = self.appearance_open;
        let me = cx.entity().downgrade();

        let header = collapsible_header("ps-app-hdr", "Appearance", Some("Global style"), open, move |_, cx| {
            let _ = me.update(cx, |this, cx| {
                this.appearance_open = !this.appearance_open;
                cx.notify();
            });
        });

        let mut card = m3_card().child(header);
        if !open {
            return card.into_any_element();
        }

        let s0 = view.style.clone();
        let set = move |wb: SharedVm, f: fn(&mut garnish_plot::PlotStyle, i8), v: i8| {
            move |_: &mut Window, cx: &mut App| {
                wb.update(cx, |w, cx| {
                    w.vm.edit_view(id, move |d| f(&mut d.style, v));
                    cx.notify();
                });
            }
        };

        let backgrounds: [(&'static str, Option<&'static str>); 5] = [
            ("Theme", None),
            ("White", Some("#ffffff")),
            ("Paper", Some("#f6f4ef")),
            ("Slate", Some("#1d1f23")),
            ("Black", Some("#000000")),
        ];
        let bg_row = h_flex().flex_wrap().gap(px(4.0)).children(backgrounds.into_iter().enumerate().map(|(i, (label, hex))| {
            let on = s0.background.as_deref() == hex;
            let wb = self.wb.clone();
            tonal_pill(format!("ps-bg-{id}-{i}"), label, on, move |_, cx| {
                let hex = hex.map(String::from);
                wb.update(cx, |w, cx| {
                    w.vm.edit_view(id, move |d| {
                        d.style.background = hex.clone();
                        d.style.foreground = hex.as_deref().map(|h| {
                            if h == "#1d1f23" || h == "#000000" {
                                "#e8eaed".to_string()
                            } else {
                                "#222222".to_string()
                            }
                        });
                    });
                    cx.notify();
                });
            })
        }));

        let toggle = |key: &'static str, label: &'static str, on: bool, f: fn(&mut garnish_plot::PlotStyle, i8)| {
            let wb = self.wb.clone();
            Checkbox::new(SharedString::from(format!("ps-{key}-{id}")))
                .checked(on)
                .label(label)
                .on_click(move |v: &bool, _, cx| {
                    let v = i8::from(*v);
                    wb.update(cx, |w, cx| {
                        w.vm.edit_view(id, move |d| f(&mut d.style, v));
                        cx.notify();
                    });
                })
        };

        let stepper = |key: &'static str, label: &'static str, value: String, f: fn(&mut garnish_plot::PlotStyle, i8)| {
            let (a, b) = (set(self.wb.clone(), f, -1), set(self.wb.clone(), f, 1));
            field_row(
                label,
                h_flex()
                    .gap(px(4.0))
                    .items_center()
                    .child(
                        Button::new(SharedString::from(format!("ps-{key}-dn-{id}")))
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Minus))
                            .on_click(move |_, w, cx| a(w, cx)),
                    )
                    .child(
                        div()
                            .w(px(44.0))
                            .text_center()
                            .text_xs()
                            .font_family(theme::fonts::MONO)
                            .text_color(color::text())
                            .child(value),
                    )
                    .child(
                        Button::new(SharedString::from(format!("ps-{key}-up-{id}")))
                            .ghost()
                            .xsmall()
                            .icon(Icon::new(IconName::Plus))
                            .on_click(move |_, w, cx| b(w, cx)),
                    )
                    .into_any_element(),
            )
        };

        let numbers = h_flex().flex_wrap().gap(px(4.0)).children(
            [
                ("Auto", garnish_plot::NumberFormat::Auto),
                ("Plain", garnish_plot::NumberFormat::Plain),
                ("Scientific", garnish_plot::NumberFormat::Scientific),
            ]
            .into_iter()
            .map(|(label, nf)| {
                let wb = self.wb.clone();
                tonal_pill(format!("ps-nf-{id}-{label}"), label, s0.number_format == nf, move |_, cx| {
                    wb.update(cx, |w, cx| {
                        w.vm.edit_view(id, move |d| d.style.number_format = nf);
                        cx.notify();
                    });
                })
            }),
        );

        let legend_on = s0.legend != garnish_plot::LegendPosition::None;

        card = card
            .child(field_row("Background", bg_row.into_any_element()))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(theme::MD))
                    .child(toggle("grid", "Grid lines", s0.grid.unwrap_or(true), |s, v| s.grid = Some(v != 0)))
                    .child(toggle("axes", "Axis lines", s0.axis_lines.unwrap_or(true), |s, v| s.axis_lines = Some(v != 0)))
                    .child(toggle("legend", "Legend", legend_on, |s, v| {
                        s.legend = if v != 0 {
                            garnish_plot::LegendPosition::Right
                        } else {
                            garnish_plot::LegendPosition::None
                        }
                    })),
            )
            .child(field_row("Numbers", numbers.into_any_element()))
            .child(stepper("ticks", "Ticks", s0.ticks.unwrap_or(6).to_string(), |s, v| {
                s.ticks = Some((s.ticks.unwrap_or(6) as i64 + v as i64).clamp(2, 20) as usize);
            }))
            .child(stepper("dec", "Decimals", s0.decimals.unwrap_or(2).to_string(), |s, v| {
                s.decimals = Some((s.decimals.unwrap_or(2) as i64 + v as i64).clamp(0, 8) as usize);
            }))
            .child(stepper(
                "font",
                "Text size",
                format!("{:.0}%", s0.font_scale.unwrap_or(1.0) * 100.0),
                |s, v| {
                    s.font_scale = Some((s.font_scale.unwrap_or(1.0) + 0.1 * v as f64).clamp(0.6, 2.0));
                },
            ))
            .child(stepper(
                "pt",
                "Point size",
                format!("{:.0}%", s0.point_scale.unwrap_or(1.0) * 100.0),
                |s, v| {
                    s.point_scale = Some((s.point_scale.unwrap_or(1.0) + 0.25 * v as f64).clamp(0.25, 4.0));
                },
            ));

        card.into_any_element()
    }
}

impl Render for PlotSettingsPanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = self.wb.read(cx).vm.selected_view().cloned();
        let Some(view) = view else {
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .p(px(theme::LG))
                .gap(px(theme::SM))
                .child(Icon::new(IconName::Palette).large().text_color(color::text_muted()))
                .child(
                    div()
                        .text_xs()
                        .text_color(color::text_muted())
                        .text_center()
                        .child("Select a plot view to configure its type, columns, and style."),
                )
                .into_any_element();
        };

        let title = view.title();
        let plot_type = self.plot_type_card(&view, cx);
        let data = self.data_card(&view, cx);
        let overlays = self.overlays_card(&view, cx);
        let appearance = self.appearance_card(&view, cx);

        v_flex()
            .w_full()
            .gap(px(12.0))
            .child(
                v_flex()
                    .gap(px(2.0))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::text_muted())
                            .child("PLOT SETTINGS"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::text())
                            .truncate()
                            .child(title),
                    ),
            )
            .child(plot_type)
            .child(data)
            .children(overlays)
            .child(appearance)
            .into_any_element()
    }
}
