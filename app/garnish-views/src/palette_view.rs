//! Adobe-Express-style colour palette creator modal: interactive multi-handle colour wheel,
//! harmony rule buttons, tall vertical colour strips with lock toggles, live CVD preview
//! (`Normal | Deuteranopia | Protanopia | Tritanopia`), and save to `.garnish/palettes/`.

use std::collections::BTreeMap;

use garnish_viewmodels::session::{
    CvdMode, HarmonyRule, PaletteKind, PaletteSpec, generate_harmony, hsl_to_hex, simulate_cvd,
};
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Sizable as _, h_flex, v_flex};
use gpui::{
    Bounds, Context, Corners, FontWeight, InteractiveElement as _, IntoElement, MouseButton, MouseDownEvent,
    ParentElement as _, Render, SharedString, Styled as _, Window, canvas, div, fill,
    point, px, rgb, size,
};
use kitchen_ui::theme::{self, color};

use crate::SharedVm;

fn hex_to_hsla(hex: &str) -> gpui::Hsla {
    let s = hex.trim().trim_start_matches('#');
    let code = u32::from_str_radix(s, 16).unwrap_or(0x888888);
    rgb(code).into()
}

/// Interactive palette creator overlay modal.
pub struct PaletteCreatorModal {
    wb: SharedVm,
    hue: f32,
    rule: HarmonyRule,
    count: usize,
    sat: f32,
    lit: f32,
    cvd: CvdMode,
    locked: BTreeMap<usize, String>,
    counter: usize,
}

impl PaletteCreatorModal {
    pub fn new(wb: SharedVm) -> Self {
        Self {
            wb,
            hue: 24.0,
            rule: HarmonyRule::Triad,
            count: 5,
            sat: 72.0,
            lit: 50.0,
            cvd: CvdMode::Normal,
            locked: BTreeMap::new(),
            counter: 1,
        }
    }

    fn base_colors(&self) -> Vec<String> {
        generate_harmony(self.hue, self.rule, self.count, self.sat, self.lit, &self.locked)
    }
}

impl Render for PaletteCreatorModal {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let base_cols = self.base_colors();
        let shown_cols: Vec<String> = base_cols.iter().map(|c| simulate_cvd(c, self.cvd)).collect();

        // Top CVD mode tabs
        let cvd_tabs = CvdMode::ALL.into_iter().enumerate().map(|(i, mode)| {
            let active = self.cvd == mode;
            let b = Button::new(SharedString::from(format!("pal-cvd-{i}")))
                .xsmall()
                .label(mode.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.cvd = mode;
                    cx.notify();
                }));
            if active { b.primary() } else { b.ghost() }
        });

        // Harmony rule buttons
        let harmony_btns = HarmonyRule::ALL.into_iter().enumerate().map(|(i, rule)| {
            let active = self.rule == rule;
            let b = Button::new(SharedString::from(format!("pal-harm-{i}")))
                .xsmall()
                .label(rule.label())
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.rule = rule;
                    cx.notify();
                }));
            if active { b.primary() } else { b.outline() }
        });

        // Interactive colour wheel (36 hue wedges + harmony dots)
        let wheel_hue = self.hue;
        let wheel_rule = self.rule;
        let wheel_cols = shown_cols.clone();
        let wheel = div()
            .id("pal-wheel-wrap")
            .w(px(180.0))
            .h(px(180.0))
            .rounded_full()
            .overflow_hidden()
            .border_1()
            .border_color(color::border())
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _ev: &MouseDownEvent, _, cx| {
                    // Clicking rotates the base hue by 24 deg for crisp deterministic stepping
                    this.hue = (this.hue + 24.0) % 360.0;
                    cx.notify();
                }),
            )
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, _| {
                        let cx_f = bounds.origin.x.as_f32() + bounds.size.width.as_f32() * 0.5;
                        let cy_f = bounds.origin.y.as_f32() + bounds.size.height.as_f32() * 0.5;
                        let rad = bounds.size.width.as_f32().min(bounds.size.height.as_f32()) * 0.46;
                        // Ring of 36 saturated hue dots forming a clean wheel
                        for step in 0..36 {
                            let deg = step as f32 * 10.0;
                            let a = deg.to_radians();
                            let px_x = cx_f + a.cos() * rad * 0.82;
                            let px_y = cy_f + a.sin() * rad * 0.82;
                            let hex = hsl_to_hex(deg, 82.0, 52.0);
                            let dot = Bounds::new(point(px(px_x - 10.0), px(px_y - 10.0)), size(px(20.0), px(20.0)));
                            window.paint_quad(fill(dot, hex_to_hsla(&hex)).corner_radii(Corners::all(px(10.0))));
                        }
                        // Harmony indicator handles
                        let offsets = wheel_rule.offsets();
                        for (i, col) in wheel_cols.iter().enumerate() {
                            let off = offsets.get(i).copied().unwrap_or(0.0);
                            let a = (wheel_hue + off).to_radians();
                            let d = if i == 0 { rad * 0.82 } else { rad * 0.54 };
                            let hx = cx_f + a.cos() * d;
                            let hy = cy_f + a.sin() * d;
                            let ring = Bounds::new(point(px(hx - 9.0), px(hy - 9.0)), size(px(18.0), px(18.0)));
                            window.paint_quad(fill(ring, gpui::white()).corner_radii(Corners::all(px(9.0))));
                            let inner = Bounds::new(point(px(hx - 6.5), px(hy - 6.5)), size(px(13.0), px(13.0)));
                            window.paint_quad(fill(inner, hex_to_hsla(col)).corner_radii(Corners::all(px(6.5))));
                        }
                    },
                )
                .size_full(),
            );

        // Tall Adobe-Express-style vertical colour strips
        let strips = shown_cols.iter().enumerate().map(|(i, shown)| {
            let orig = base_cols[i].clone();
            let orig_for_lock = orig.clone();
            let is_locked = self.locked.contains_key(&i);
            v_flex()
                .flex_1()
                .h(px(230.0))
                .justify_between()
                .p(px(theme::SM))
                .bg(hex_to_hsla(shown))
                .child(
                    h_flex().justify_end().child(
                        Button::new(SharedString::from(format!("pal-lock-{i}")))
                            .ghost()
                            .xsmall()
                            .label(if is_locked { "Locked" } else { "Lock" })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                if this.locked.contains_key(&i) {
                                    this.locked.remove(&i);
                                } else {
                                    this.locked.insert(i, orig_for_lock.clone());
                                }
                                cx.notify();
                            })),
                    ),
                )
                .child(
                    div()
                        .px(px(6.0))
                        .py(px(3.0))
                        .rounded(px(theme::RADIUS_SM))
                        .bg(gpui::black().opacity(0.42))
                        .text_xs()
                        .font_family(theme::fonts::MONO)
                        .text_color(gpui::white())
                        .child(orig),
                )
        });

        let contrast_ok = self.lit <= 68.0;
        let wb_close = self.wb.clone();
        let wb_save = self.wb.clone();
        let cols_to_save = base_cols.clone();
        let save_name = format!("Custom {}", self.counter);

        div()
            .size_full()
            .bg(gpui::black().opacity(0.55))
            .flex()
            .items_center()
            .justify_center()
            .p(px(theme::XL))
            .child(
                v_flex()
                    .w(px(740.0))
                    .max_w_full()
                    .bg(color::panel())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS_LG))
                    .overflow_hidden()
                    // Header
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .px(px(theme::LG))
                            .py(px(theme::SM))
                            .bg(color::raised())
                            .border_b_1()
                            .border_color(color::border())
                            .child(
                                h_flex()
                                    .gap(px(theme::SM))
                                    .items_center()
                                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child("Create palette"))
                                    .children(cvd_tabs)
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(if contrast_ok { color::success() } else { color::warning() })
                                            .child(if contrast_ok { "Distinct & legible" } else { "Weak contrast on white" }),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap(px(theme::XS))
                                    .child(
                                        Button::new("pal-random")
                                            .outline()
                                            .xsmall()
                                            .label("Random")
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.hue = (this.hue + 47.0) % 360.0;
                                                cx.notify();
                                            })),
                                    )
                                    .child(
                                        Button::new("pal-close")
                                            .ghost()
                                            .xsmall()
                                            .label("×")
                                            .on_click(move |_, _, cx| {
                                                wb_close.update(cx, |_, cx| cx.emit(crate::WorkbenchEvent::DismissWelcome));
                                            }),
                                    ),
                            ),
                    )
                    // Body
                    .child(
                        h_flex()
                            .gap(px(theme::LG))
                            .p(px(theme::LG))
                            .child(
                                v_flex()
                                    .w(px(200.0))
                                    .flex_none()
                                    .items_center()
                                    .gap(px(theme::MD))
                                    .child(wheel)
                                    .child(
                                        v_flex()
                                            .w_full()
                                            .gap(px(theme::XS))
                                            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text_muted()).child("HARMONY"))
                                            .child(h_flex().flex_wrap().gap(px(4.0)).children(harmony_btns)),
                                    )
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .justify_between()
                                            .items_center()
                                            .child(div().text_xs().text_color(color::text_muted()).child(format!("Colours: {}", self.count)))
                                            .child(
                                                h_flex()
                                                    .gap(px(4.0))
                                                    .child(Button::new("pal-c-dec").outline().xsmall().label("−").on_click(cx.listener(|this, _, _, cx| {
                                                        this.count = this.count.saturating_sub(1).max(3);
                                                        cx.notify();
                                                    })))
                                                    .child(Button::new("pal-c-inc").outline().xsmall().label("+").on_click(cx.listener(|this, _, _, cx| {
                                                        this.count = (this.count + 1).min(7);
                                                        cx.notify();
                                                    }))),
                                            ),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(theme::MD))
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .rounded(px(theme::RADIUS_LG))
                                            .overflow_hidden()
                                            .border_1()
                                            .border_color(color::border())
                                            .children(strips),
                                    )
                                    .child(
                                        h_flex()
                                            .justify_between()
                                            .items_center()
                                            .child(div().text_xs().text_color(color::text_muted()).child("Click the wheel to rotate hue · Lock keeps a swatch fixed"))
                                            .child(
                                                Button::new("pal-save-apply")
                                                    .primary()
                                                    .xsmall()
                                                    .label("Save & apply")
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        let pal = PaletteSpec {
                                                            name: save_name.clone(),
                                                            kind: PaletteKind::Custom,
                                                            colors: cols_to_save.clone(),
                                                        };
                                                        this.counter += 1;
                                                        wb_save.update(cx, |w, cx| {
                                                            w.vm.add_custom_palette(pal);
                                                            cx.emit(crate::WorkbenchEvent::DismissWelcome);
                                                            cx.notify();
                                                        });
                                                    })),
                                            ),
                                    ),
                            ),
                    ),
            )
    }
}
