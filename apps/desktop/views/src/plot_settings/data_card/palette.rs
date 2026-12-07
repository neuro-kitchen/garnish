//! The palette picker: the view's palette's swatches, the list of palettes, a new one.

use gpui::assets::IconName;
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::{
    AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use kitchen_ui::theme::{self, color};

use super::super::{PlotSettingsPanel, field_row};

impl PlotSettingsPanel {
    /// The palette field of view `id`.
    pub(super) fn palette_field(&self, id: usize, cx: &mut Context<Self>) -> AnyElement {
        let vm = &self.wb.read(cx).vm;
        let palettes = vm.palettes.clone();
        let active_pal = vm.palette_of(id).clone();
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
            .child(
                div().flex_1().min_w_0().truncate().text_xs().text_color(color::text()).child(active_pal.name.clone()),
            )
            .child(swatch_strip(&active_pal.colors))
            .child(
                Icon::new(if pal_open { IconName::ChevronUp } else { IconName::ChevronDown })
                    .xsmall()
                    .text_color(color::text_muted()),
            );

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
                                w.vm.select_view_palette(id, name);
                                cx.notify();
                            });
                            let _ = me_p.update(cx, |this, cx| {
                                this.palette_open = false;
                                cx.notify();
                            });
                        })
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(if is_act { color::accent_mark() } else { color::text() })
                                .child(p.name.clone()),
                        )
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
        field_row("Palette", pal_box.into_any_element()).into_any_element()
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
