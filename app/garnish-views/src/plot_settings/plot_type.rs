//! R Graph Gallery family selector + vector icon grid card.

use garnish_viewmodels::session::{PlotGroup, StatViewDoc};
use gpui::component::tooltip::Tooltip;
use gpui::component::{h_flex, v_flex};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use kitchen_ui::theme::{self, color};

use super::{PlotSettingsPanel, card_heading, m3_card, tonal_pill};
use crate::plot_icons;

impl PlotSettingsPanel {
    pub(super) fn plot_type_card(&self, view: &StatViewDoc, cx: &mut Context<Self>) -> AnyElement {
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
}
