//! The palette creator (a floating window over the workspace): a colour wheel whose handles are
//! dragged (angle: the hue, distance from the centre: the saturation), harmony rules, a name, the
//! plots' background, strips that share the width whatever their number (lock keeps one), how the
//! palette looks to colour-blind readers (a preview row each, never a mode), and whether its
//! colours are distinct, measured as the smallest CIE ΔE between two of them.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use garnish_app_viewmodels::color::{
    CvdMode, HarmonyRule, delta_e, generate_harmony, hsl_to_hex, min_delta_e, simulate_cvd,
};
use garnish_app_viewmodels::session::{PaletteKind, PaletteSpec};
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::input::{Input, InputState};
use gpui::component::{Sizable as _, h_flex, v_flex};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AppContext as _, Bounds, Context, Corners, Entity, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, ParentElement as _, Pixels, Point, Render, SharedString, Styled as _, Window,
    canvas, div, fill, point, px, rgb, size,
};
use kitchen_ui::theme::{self, color};

use crate::{SharedVm, WorkbenchEvent};

fn hex_to_hsla(hex: &str) -> gpui::Hsla {
    let s = hex.trim().trim_start_matches('#');
    rgb(u32::from_str_radix(s, 16).unwrap_or(0x888888)).into()
}

/// The backgrounds a palette can set for its plots.
const BACKGROUNDS: [(&str, Option<&str>); 5] = [
    ("Theme", None),
    ("White", Some("#ffffff")),
    ("Paper", Some("#f6f4ef")),
    ("Slate", Some("#1d1f23")),
    ("Black", Some("#000000")),
];

/// The creator.
pub struct PaletteCreatorModal {
    wb: SharedVm,
    hue: f32,
    rule: HarmonyRule,
    count: usize,
    sat: f32,
    lit: f32,
    locked: BTreeMap<usize, String>,
    background: Option<&'static str>,
    name: Entity<InputState>,
    counter: usize,
    /// The wheel's bounds as last painted (for the drag).
    wheel: Rc<Cell<Bounds<Pixels>>>,
    dragging: bool,
}

impl PaletteCreatorModal {
    pub fn new(wb: SharedVm, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Name (e.g. Lab colours)"));
        Self {
            wb,
            hue: 24.0,
            rule: HarmonyRule::Triad,
            count: 5,
            sat: 72.0,
            lit: 50.0,
            locked: BTreeMap::new(),
            background: None,
            name,
            counter: 1,
            wheel: Rc::new(Cell::new(Bounds::default())),
            dragging: false,
        }
    }

    fn colors(&self) -> Vec<String> {
        generate_harmony(self.hue, self.rule, self.count, self.sat, self.lit, &self.locked)
    }

    /// The hue (angle) and saturation (distance) at `at` on the wheel.
    fn pick(&mut self, at: Point<Pixels>) {
        let b = self.wheel.get();
        let (cx_f, cy_f) =
            (b.origin.x.as_f32() + b.size.width.as_f32() * 0.5, b.origin.y.as_f32() + b.size.height.as_f32() * 0.5);
        let rad = b.size.width.as_f32().min(b.size.height.as_f32()) * 0.46;
        if rad <= 0.0 {
            return;
        }
        let (dx, dy) = (at.x.as_f32() - cx_f, at.y.as_f32() - cy_f);
        self.hue = dy.atan2(dx).to_degrees().rem_euclid(360.0);
        self.sat = ((dx.hypot(dy) / rad) * 100.0).clamp(15.0, 100.0);
    }

    fn close(&self, cx: &mut Context<Self>) {
        self.wb.update(cx, |_, cx| cx.emit(WorkbenchEvent::ClosePalette));
    }
}

/// One row of swatches sharing the width (any number of them).
fn swatch_row(cols: &[String], h: f32) -> gpui::Div {
    h_flex()
        .w_full()
        .h(px(h))
        .rounded(px(theme::RADIUS_SM))
        .overflow_hidden()
        .children(cols.iter().map(|c| div().flex_1().min_w_0().h_full().bg(hex_to_hsla(c))))
}

impl Render for PaletteCreatorModal {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let cols = self.colors();

        // ---- The wheel: hue ring, saturation towards the centre, a handle per colour ----
        let (hue, sat, rule, lit) = (self.hue, self.sat, self.rule, self.lit);
        let handle_cols = cols.clone();
        let bounds_out = self.wheel.clone();
        let wheel = div()
            .id("pal-wheel")
            .size(px(184.0))
            .flex_none()
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, e: &MouseDownEvent, _, cx| {
                    this.dragging = true;
                    this.pick(e.position);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, _, cx| {
                if this.dragging && e.pressed_button == Some(MouseButton::Left) {
                    this.pick(e.position);
                    cx.notify();
                } else if this.dragging {
                    this.dragging = false;
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.dragging = false;
                    cx.notify();
                }),
            )
            .child(
                canvas(
                    move |bounds, _, _| bounds_out.set(bounds),
                    move |bounds, _, window, _| {
                        let cx_f = bounds.origin.x.as_f32() + bounds.size.width.as_f32() * 0.5;
                        let cy_f = bounds.origin.y.as_f32() + bounds.size.height.as_f32() * 0.5;
                        let rad = bounds.size.width.as_f32().min(bounds.size.height.as_f32()) * 0.46;
                        // Rings from grey (centre) to full colour (edge)
                        for ring in 1..=5 {
                            let r = rad * ring as f32 / 5.0;
                            let s = ring as f32 * 20.0;
                            for step in 0..48 {
                                let deg = step as f32 * 7.5;
                                let a = deg.to_radians();
                                let (x, y) = (cx_f + a.cos() * r, cy_f + a.sin() * r);
                                let d = 4.0 + ring as f32 * 1.6;
                                let dot = Bounds::new(point(px(x - d), px(y - d)), size(px(d * 2.0), px(d * 2.0)));
                                window.paint_quad(
                                    fill(dot, hex_to_hsla(&hsl_to_hex(deg, s, lit))).corner_radii(Corners::all(px(d))),
                                );
                            }
                        }
                        // A handle per colour: the base one bigger
                        let offsets = rule.offsets();
                        for (i, col) in handle_cols.iter().enumerate() {
                            let a = (hue + offsets.get(i).copied().unwrap_or(0.0)).to_radians();
                            let d = rad * (sat / 100.0);
                            let (hx, hy) = (cx_f + a.cos() * d, cy_f + a.sin() * d);
                            let (o, n) = if i == 0 { (11.0, 8.0) } else { (8.0, 5.5) };
                            window.paint_quad(
                                fill(
                                    Bounds::new(point(px(hx - o), px(hy - o)), size(px(o * 2.0), px(o * 2.0))),
                                    gpui::white(),
                                )
                                .corner_radii(Corners::all(px(o))),
                            );
                            window.paint_quad(
                                fill(
                                    Bounds::new(point(px(hx - n), px(hy - n)), size(px(n * 2.0), px(n * 2.0))),
                                    hex_to_hsla(col),
                                )
                                .corner_radii(Corners::all(px(n))),
                            );
                        }
                    },
                )
                .size_full(),
            );

        // ---- Harmony, count, lightness ----
        let harmony: Vec<Button> = HarmonyRule::ALL
            .into_iter()
            .enumerate()
            .map(|(i, r)| {
                let b = Button::new(SharedString::from(format!("pal-harm-{i}"))).xsmall().label(r.label()).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.rule = r;
                        cx.notify();
                    }),
                );
                if self.rule == r { b.primary() } else { b.ghost() }
            })
            .collect();
        let stepper = |id: &'static str,
                       label: String,
                       dn: fn(&mut Self),
                       up: fn(&mut Self),
                       cx: &mut Context<Self>| {
            h_flex()
                .w_full()
                .justify_between()
                .items_center()
                .child(div().text_xs().text_color(color::text_muted()).child(label))
                .child(
                    h_flex()
                        .gap(px(4.0))
                        .child(
                            Button::new(SharedString::from(format!("{id}-dn"))).outline().xsmall().label("−").on_click(
                                cx.listener(move |this, _, _, cx| {
                                    dn(this);
                                    cx.notify();
                                }),
                            ),
                        )
                        .child(
                            Button::new(SharedString::from(format!("{id}-up"))).outline().xsmall().label("+").on_click(
                                cx.listener(move |this, _, _, cx| {
                                    up(this);
                                    cx.notify();
                                }),
                            ),
                        ),
                )
        };
        let count_row = stepper(
            "pal-count",
            format!("Colours: {}", self.count),
            |m| m.count = m.count.saturating_sub(1).max(2),
            |m| m.count = (m.count + 1).min(7),
            cx,
        );
        let lit_row = stepper(
            "pal-lit",
            format!("Lightness: {:.0}%", self.lit),
            |m| m.lit = (m.lit - 5.0).max(20.0),
            |m| m.lit = (m.lit + 5.0).min(80.0),
            cx,
        );

        // ---- The strips: share the width, lock on each ----
        let strips: Vec<gpui::Div> = cols
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let locked = self.locked.contains_key(&i);
                let keep = c.clone();
                let on_dark = garnish_app_viewmodels::color::relative_luminance(c) < 0.35;
                let ink = if on_dark { gpui::white() } else { gpui::black() };
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h(px(150.0))
                    .justify_between()
                    .p(px(6.0))
                    .bg(hex_to_hsla(c))
                    .child(
                        h_flex().justify_end().child(
                            Button::new(SharedString::from(format!("pal-lock-{i}")))
                                .ghost()
                                .xsmall()
                                .icon(gpui::component::Icon::new(if locked {
                                    gpui::assets::IconName::Check
                                } else {
                                    gpui::assets::IconName::Plus
                                }))
                                .tooltip(if locked {
                                    "Locked: kept while the others change"
                                } else {
                                    "Lock this colour"
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.locked.remove(&i).is_none() {
                                        this.locked.insert(i, keep.clone());
                                    }
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(
                        div()
                            .w_full()
                            .truncate()
                            .text_xs()
                            .font_family(theme::fonts::MONO)
                            .text_color(ink)
                            .child(c.trim_start_matches('#').to_uppercase()),
                    )
            })
            .collect();

        // ---- The background and a sample on it ----
        let bg_hex = self.background.unwrap_or(if kitchen_ui::theme::is_dark() { "#1d1f23" } else { "#ffffff" });
        let backgrounds: Vec<Button> = BACKGROUNDS
            .into_iter()
            .enumerate()
            .map(|(i, (label, hex))| {
                let b = Button::new(SharedString::from(format!("pal-bg-{i}"))).xsmall().label(label).on_click(
                    cx.listener(move |this, _, _, cx| {
                        this.background = hex;
                        cx.notify();
                    }),
                );
                if self.background == hex { b.primary() } else { b.ghost() }
            })
            .collect();
        let sample_cols = cols.clone();
        let sample = div()
            .h(px(70.0))
            .w_full()
            .rounded(px(theme::RADIUS_SM))
            .border_1()
            .border_color(color::border())
            .bg(hex_to_hsla(bg_hex))
            .child(
                canvas(
                    |_, _, _| (),
                    move |b, _, window, _| {
                        let n = sample_cols.len().max(1);
                        let w = b.size.width.as_f32() / n as f32;
                        for (i, c) in sample_cols.iter().enumerate() {
                            for k in 0..6 {
                                let x = b.origin.x.as_f32() + w * i as f32 + w * (0.2 + 0.12 * k as f32);
                                let y = b.origin.y.as_f32()
                                    + b.size.height.as_f32() * (0.25 + 0.5 * (((i * 7 + k * 3) % 5) as f32 / 4.0));
                                window.paint_quad(
                                    fill(
                                        Bounds::new(point(px(x - 3.5), px(y - 3.5)), size(px(7.0), px(7.0))),
                                        hex_to_hsla(c),
                                    )
                                    .corner_radii(Corners::all(px(3.5))),
                                );
                            }
                        }
                    },
                )
                .size_full(),
            );
        let weakest_on_bg = cols.iter().map(|c| delta_e(c, bg_hex)).fold(f64::INFINITY, f64::min);

        // ---- Distinctness, measured: the smallest ΔE, for everyone and for each colour blindness ----
        let measure = |cs: &[String]| min_delta_e(cs).map(|(d, _, _)| d).unwrap_or(100.0);
        let verdict = |d: f64| -> (&'static str, gpui::Hsla) {
            if d >= 20.0 {
                ("distinct", color::success())
            } else if d >= 10.0 {
                ("close", color::warning())
            } else {
                ("too similar", color::danger())
            }
        };
        let normal = measure(&cols);
        let (word, tint) = verdict(normal);
        let cvd_rows = CvdMode::ALL.into_iter().filter(|m| *m != CvdMode::Normal).map(|m| {
            let seen: Vec<String> = cols.iter().map(|c| simulate_cvd(c, m)).collect();
            let d = measure(&seen);
            let (w, t) = verdict(d);
            h_flex()
                .gap(px(theme::SM))
                .items_center()
                .child(div().w(px(92.0)).flex_none().text_xs().text_color(color::text_muted()).child(m.label()))
                .child(div().flex_1().min_w_0().child(swatch_row(&seen, 16.0)))
                .child(
                    div()
                        .w(px(110.0))
                        .flex_none()
                        .text_xs()
                        .font_family(theme::fonts::MONO)
                        .text_color(t)
                        .child(format!("ΔE {d:.0} · {w}")),
                )
        });

        // ---- Save ----
        let typed = self.name.read(cx).value().to_string();
        let name = if typed.trim().is_empty() { format!("Custom {}", self.counter) } else { typed.trim().to_string() };
        let (to_save, bg_save) = (cols.clone(), self.background.map(String::from));

        let _ = window;
        div()
            .size_full()
            .bg(gpui::black().opacity(0.55))
            .flex()
            .items_center()
            .justify_center()
            .p(px(theme::XL))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, _, cx| this.close(cx)))
            .child(
                v_flex()
                    .id("pal-window")
                    .w(px(780.0))
                    .max_w_full()
                    .max_h_full()
                    .bg(color::panel())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS_LG))
                    .overflow_hidden()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        h_flex()
                            .px(px(theme::LG))
                            .py(px(theme::SM))
                            .gap(px(theme::MD))
                            .items_center()
                            .bg(color::raised())
                            .border_b_1()
                            .border_color(color::border())
                            .child(
                                div()
                                    .flex_none()
                                    .text_sm()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::text())
                                    .child("New palette"),
                            )
                            .child(div().flex_1().min_w_0().child(Input::new(&self.name).small()))
                            .child(Button::new("pal-random").outline().xsmall().label("Shuffle").on_click(cx.listener(
                                |this, _, _, cx| {
                                    this.hue = (this.hue + 47.0) % 360.0;
                                    cx.notify();
                                },
                            )))
                            .child(
                                Button::new("pal-close")
                                    .ghost()
                                    .xsmall()
                                    .icon(gpui::component::Icon::new(gpui::assets::IconName::Close))
                                    .tooltip("Close")
                                    .on_click(cx.listener(|this, _, _, cx| this.close(cx))),
                            ),
                    )
                    .child(
                        h_flex()
                            .items_start()
                            .gap(px(theme::LG))
                            .p(px(theme::LG))
                            .child(
                                v_flex()
                                    .w(px(204.0))
                                    .flex_none()
                                    .items_center()
                                    .gap(px(theme::SM))
                                    .child(wheel)
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(color::text_muted())
                                            .child("Drag: around for hue, inwards for softer"),
                                    )
                                    .child(
                                        v_flex()
                                            .w_full()
                                            .gap(px(4.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(color::text_muted())
                                                    .child("HARMONY"),
                                            )
                                            .child(h_flex().flex_wrap().gap(px(4.0)).children(harmony)),
                                    )
                                    .child(count_row)
                                    .child(lit_row),
                            )
                            .child(
                                v_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(px(theme::MD))
                                    .child(
                                        h_flex()
                                            .w_full()
                                            .rounded(px(theme::RADIUS))
                                            .overflow_hidden()
                                            .border_1()
                                            .border_color(color::border())
                                            .children(strips),
                                    )
                                    .child(
                                        h_flex()
                                            .gap(px(theme::SM))
                                            .items_center()
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_family(theme::fonts::MONO)
                                                    .text_color(tint)
                                                    .child(format!("Smallest ΔE {normal:.0}: {word}")),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(color::text_muted())
                                                    .child("(20+ reads at a glance; under 10 is easily confused)"),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .gap(px(4.0))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(FontWeight::SEMIBOLD)
                                                    .text_color(color::text_muted())
                                                    .child("AS COLOUR-BLIND READERS SEE IT"),
                                            )
                                            .children(cvd_rows),
                                    )
                                    .child(
                                        v_flex()
                                            .gap(px(4.0))
                                            .child(
                                                h_flex()
                                                    .gap(px(theme::SM))
                                                    .items_center()
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_weight(FontWeight::SEMIBOLD)
                                                            .text_color(color::text_muted())
                                                            .child("PLOT BACKGROUND"),
                                                    )
                                                    .children(backgrounds),
                                            )
                                            .child(sample)
                                            .when(weakest_on_bg < 15.0, |d| {
                                                d.child(div().text_xs().text_color(color::warning()).child(format!(
                                                    "One colour is close to the background (ΔE {weakest_on_bg:.0})"
                                                )))
                                            }),
                                    ),
                            ),
                    )
                    .child(
                        h_flex()
                            .justify_end()
                            .gap(px(theme::SM))
                            .px(px(theme::LG))
                            .py(px(theme::SM))
                            .border_t_1()
                            .border_color(color::border())
                            .child(
                                Button::new("pal-cancel")
                                    .ghost()
                                    .small()
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| this.close(cx))),
                            )
                            .child(Button::new("pal-save").primary().small().label("Save & use").on_click(
                                cx.listener(move |this, _, _, cx| {
                                    let pal = PaletteSpec {
                                        name: name.clone(),
                                        kind: PaletteKind::Custom,
                                        colors: to_save.clone(),
                                        background: bg_save.clone(),
                                    };
                                    this.counter += 1;
                                    this.wb.update(cx, |w, cx| {
                                        w.vm.add_custom_palette(pal);
                                        cx.emit(WorkbenchEvent::ClosePalette);
                                        cx.notify();
                                    });
                                }),
                            )),
                    ),
            )
    }
}
