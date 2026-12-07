//! Progressive-disclosure Overlays & Typography/Appearance sections.
//!
//! Features a Background dropdown (instead of 5 wrapped boxes), Font family selector,
//! Tick angle (0° / 30° / 45° / 90°), Tick marks (Out / In / None), and quiet neutral segmented tracks.

use garnish_plot::TickDirection;
use garnish_viewmodels::session::{BracketLabel, ViewDoc};
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::{Icon, Sizable as _, h_flex};
use gpui::{AnyElement, App, Context, IntoElement, ParentElement as _, SharedString, Styled as _, Window, div, px};
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::MenuSelect;

use super::{PlotSettingsPanel, collapsible_header, field_row, section_box, seg_item, seg_track};
use crate::SharedVm;

impl PlotSettingsPanel {
    pub(super) fn overlays_card(&self, view: &ViewDoc, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !view.kind.compares_groups() {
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

        let mut card = section_box(true).child(header);
        if open {
            let (wb_ci, wb_pts, wb_brk) = (self.wb.clone(), self.wb.clone(), self.wb.clone());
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
            if view.kind.compares_groups() {
                row = row
                    .child(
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
                    )
                    .child(
                        Checkbox::new(SharedString::from(format!("ps-brk-{id}")))
                            .checked(view.draw_overlay)
                            .label("p-value brackets")
                            .on_click(move |v: &bool, _, cx| {
                                let v = *v;
                                wb_brk.update(cx, |w, cx| {
                                    w.vm.edit_view(id, move |d| d.draw_overlay = v);
                                    cx.notify();
                                });
                            }),
                    );
            }
            card = card.child(row);
            if view.kind.compares_groups() && view.draw_overlay {
                let wb_s1 = self.wb.clone();
                let wb_s2 = self.wb.clone();
                let fmt_track = seg_track()
                    .child(seg_item(
                        format!("ps-bs-st-{id}"),
                        "Stars (*)",
                        view.bracket_style == BracketLabel::Stars,
                        move |_, cx| {
                            wb_s1.update(cx, |w, cx| {
                                w.vm.edit_view(id, |d| d.bracket_style = BracketLabel::Stars);
                                cx.notify();
                            });
                        },
                    ))
                    .child(seg_item(
                        format!("ps-bs-ex-{id}"),
                        "Exact p",
                        view.bracket_style == BracketLabel::ExactP,
                        move |_, cx| {
                            wb_s2.update(cx, |w, cx| {
                                w.vm.edit_view(id, |d| d.bracket_style = BracketLabel::ExactP);
                                cx.notify();
                            });
                        },
                    ));
                card = card.child(field_row("Bracket text", fmt_track.into_any_element()));
            }
        }

        Some(card.into_any_element())
    }

    pub(super) fn appearance_card(&self, view: &ViewDoc, cx: &mut Context<Self>) -> AnyElement {
        let id = view.id;
        let open = self.appearance_open;
        let me = cx.entity().downgrade();

        let header =
            collapsible_header("ps-app-hdr", "Typography & appearance", Some("Global style"), open, move |_, cx| {
                let _ = me.update(cx, |this, cx| {
                    this.appearance_open = !this.appearance_open;
                    cx.notify();
                });
            });

        let mut card = section_box(true).child(header);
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

        // 1. Background Dropdown (replaces 5 boxed buttons!)
        let backgrounds: [(&'static str, Option<&'static str>); 5] = [
            ("Theme", None),
            ("White", Some("#ffffff")),
            ("Paper", Some("#f6f4ef")),
            ("Slate", Some("#1d1f23")),
            ("Black", Some("#000000")),
        ];
        let bg_labels: Vec<SharedString> = backgrounds.iter().map(|(l, _)| SharedString::from(*l)).collect();
        let bg_at = backgrounds.iter().position(|(_, hex)| s0.background.as_deref() == *hex).or(Some(0));
        let wb_bg = self.wb.clone();
        let bg_select =
            MenuSelect::new(SharedString::from(format!("ps-bg-sel-{id}")), bg_labels, bg_at, move |i, _, cx| {
                let hex = backgrounds.get(i).and_then(|(_, h)| *h).map(String::from);
                wb_bg.update(cx, |w, cx| {
                    w.vm.edit_view(id, move |d| {
                        d.style.background = hex.clone();
                        d.style.foreground = hex.as_deref().map(|h| {
                            if h == "#1d1f23" || h == "#000000" { "#e8eaed".to_string() } else { "#222222".to_string() }
                        });
                    });
                    cx.notify();
                });
            });

        // 2. Font family dropdown
        let fonts: [(&'static str, Option<&'static str>); 5] = [
            ("Theme default", None),
            ("Inter", Some("Inter")),
            ("Helvetica / Sans", Some("Helvetica")),
            ("Georgia / Serif", Some("Georgia")),
            ("JetBrains Mono", Some("JetBrains Mono")),
        ];
        let font_labels: Vec<SharedString> = fonts.iter().map(|(l, _)| SharedString::from(*l)).collect();
        let font_at = fonts.iter().position(|(_, f)| s0.font_family.as_deref() == *f).or(Some(0));
        let wb_font = self.wb.clone();
        let font_select =
            MenuSelect::new(SharedString::from(format!("ps-font-sel-{id}")), font_labels, font_at, move |i, _, cx| {
                let fam = fonts.get(i).and_then(|(_, f)| *f).map(String::from);
                wb_font.update(cx, |w, cx| {
                    w.vm.edit_view(id, move |d| d.style.font_family = fam.clone());
                    cx.notify();
                });
            });

        // 3. Tick angle segmented track (0°, 30°, 45°, 90°)
        let tick_angles = seg_track().children([0u16, 30, 45, 90].into_iter().map(|ang| {
            let wb = self.wb.clone();
            seg_item(format!("ps-ang-{id}-{ang}"), format!("{ang}°"), s0.tick_angle == ang, move |_, cx| {
                wb.update(cx, |w, cx| {
                    w.vm.edit_view(id, move |d| d.style.tick_angle = ang);
                    cx.notify();
                });
            })
        }));

        // 4. Tick marks direction segmented track (Out, In, None)
        let tick_dirs = seg_track().children(
            [("Out", TickDirection::Out), ("In", TickDirection::In), ("None", TickDirection::None)].into_iter().map(
                |(lbl, dir)| {
                    let wb = self.wb.clone();
                    seg_item(format!("ps-tdir-{id}-{lbl}"), lbl, s0.tick_direction == dir, move |_, cx| {
                        wb.update(cx, |w, cx| {
                            w.vm.edit_view(id, move |d| d.style.tick_direction = dir);
                            cx.notify();
                        });
                    })
                },
            ),
        );

        // 5. Number format segmented track (Auto, Plain, Sci)
        let numbers = seg_track().children(
            [
                ("Auto", garnish_plot::NumberFormat::Auto),
                ("Plain", garnish_plot::NumberFormat::Plain),
                ("Sci", garnish_plot::NumberFormat::Scientific),
            ]
            .into_iter()
            .map(|(label, nf)| {
                let wb = self.wb.clone();
                seg_item(format!("ps-nf-{id}-{label}"), label, s0.number_format == nf, move |_, cx| {
                    wb.update(cx, |w, cx| {
                        w.vm.edit_view(id, move |d| d.style.number_format = nf);
                        cx.notify();
                    });
                })
            }),
        );

        let toggle = |key: &'static str, label: &'static str, on: bool, f: fn(&mut garnish_plot::PlotStyle, i8)| {
            let wb = self.wb.clone();
            Checkbox::new(SharedString::from(format!("ps-{key}-{id}"))).checked(on).label(label).on_click(
                move |v: &bool, _, cx| {
                    let v = i8::from(*v);
                    wb.update(cx, |w, cx| {
                        w.vm.edit_view(id, move |d| f(&mut d.style, v));
                        cx.notify();
                    });
                },
            )
        };

        let stepper =
            |key: &'static str, label: &'static str, value: String, f: fn(&mut garnish_plot::PlotStyle, i8)| {
                let (a, b) = (set(self.wb.clone(), f, -1), set(self.wb.clone(), f, 1));
                field_row(
                    label,
                    h_flex()
                        .justify_end()
                        .child(
                            h_flex()
                                .p(px(2.0))
                                .gap(px(2.0))
                                .items_center()
                                .bg(color::canvas())
                                .rounded(px(theme::RADIUS_SM))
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
                                ),
                        )
                        .into_any_element(),
                )
            };

        let legend_on = s0.legend != garnish_plot::LegendPosition::None;

        card = card
            .child(field_row("Background", bg_select.into_any_element()))
            .child(field_row("Font family", font_select.into_any_element()))
            .child(field_row("Tick angle", tick_angles.into_any_element()))
            .child(field_row("Tick marks", tick_dirs.into_any_element()))
            .child(field_row("Numbers", numbers.into_any_element()))
            .child(
                h_flex()
                    .flex_wrap()
                    .gap(px(theme::MD))
                    .child(toggle("grid", "Grid", s0.grid.unwrap_or(true), |s, v| s.grid = Some(v != 0)))
                    .child(toggle("axes", "Axes", s0.axis_lines.unwrap_or(true), |s, v| s.axis_lines = Some(v != 0)))
                    .child(toggle("legend", "Legend", legend_on, |s, v| {
                        s.legend = if v != 0 {
                            garnish_plot::LegendPosition::Right
                        } else {
                            garnish_plot::LegendPosition::None
                        }
                    })),
            )
            .child(stepper("ticks", "Ticks", s0.ticks.unwrap_or(6).to_string(), |s, v| {
                s.ticks = Some((s.ticks.unwrap_or(6) as i64 + v as i64).clamp(2, 20) as usize);
            }))
            .child(stepper("dec", "Decimals", s0.decimals.unwrap_or(2).to_string(), |s, v| {
                s.decimals = Some((s.decimals.unwrap_or(2) as i64 + v as i64).clamp(0, 8) as usize);
            }))
            .child(stepper("font", "Text size", format!("{:.0}%", s0.font_scale.unwrap_or(1.0) * 100.0), |s, v| {
                s.font_scale = Some((s.font_scale.unwrap_or(1.0) + 0.1 * v as f64).clamp(0.6, 2.0));
            }))
            .child(stepper("pt", "Point size", format!("{:.0}%", s0.point_scale.unwrap_or(1.0) * 100.0), |s, v| {
                s.point_scale = Some((s.point_scale.unwrap_or(1.0) + 0.25 * v as f64).clamp(0.25, 4.0));
            }));

        card.into_any_element()
    }
}
