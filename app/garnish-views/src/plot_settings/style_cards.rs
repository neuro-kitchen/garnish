//! Progressive-disclosure Overlays & Appearance (Global Style) cards.

use garnish_viewmodels::session::StatViewDoc;
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::{Icon, Sizable as _, h_flex};
use gpui::{AnyElement, App, Context, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div, px};
use kitchen_ui::theme::{self, color};

use super::{PlotSettingsPanel, collapsible_header, field_row, m3_card, tonal_pill};
use crate::SharedVm;

impl PlotSettingsPanel {
    pub(super) fn overlays_card(&self, view: &StatViewDoc, cx: &mut Context<Self>) -> Option<AnyElement> {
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

    pub(super) fn appearance_card(&self, view: &StatViewDoc, cx: &mut Context<Self>) -> AnyElement {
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
