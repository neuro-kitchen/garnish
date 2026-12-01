//! R Graph Gallery family selector + crisp vector icon grid.

use garnish_viewmodels::session::{PlotGroup, StatViewDoc};
use gpui::component::tooltip::Tooltip;
use gpui::component::{h_flex, v_flex};
use gpui::{
    AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, div, px,
};
use kitchen_ui::theme::{self, color};

use super::{PlotSettingsPanel, card_heading, section_box};
use crate::plot_icons;

impl PlotSettingsPanel {
    pub(super) fn plot_type_card(&self, view: &StatViewDoc, cx: &mut Context<Self>) -> AnyElement {
        let id = view.id;
        let current_kind = view.kind;
        let active_group = self.active_group;

        // Tidy 2×3 family pill grid (no redundant corner label)
        let fam_btn = |group: PlotGroup| {
            let active = group == active_group;
            let me = cx.entity().downgrade();
            div()
                .id(SharedString::from(format!("ps-fam-{id}-{}", group.label())))
                .flex_1()
                .py(px(5.0))
                .px(px(6.0))
                .rounded(px(theme::RADIUS_SM))
                .bg(if active { color::control() } else { color::raised() })
                .text_center()
                .truncate()
                .text_xs()
                .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
                .text_color(if active { color::text() } else { color::text_muted() })
                .cursor_pointer()
                .hover(|d| d.bg(color::hover()))
                .on_click(move |_, _, cx| {
                    let _ = me.update(cx, |this, cx| {
                        this.active_group = group;
                        cx.notify();
                    });
                })
                .child(group.label())
        };
        let family_grid = v_flex()
            .w_full()
            .gap(px(4.0))
            .child(
                h_flex()
                    .w_full()
                    .gap(px(4.0))
                    .child(fam_btn(PlotGroup::Distribution))
                    .child(fam_btn(PlotGroup::Correlation))
                    .child(fam_btn(PlotGroup::Ranking)),
            )
            .child(
                h_flex()
                    .w_full()
                    .gap(px(4.0))
                    .child(fam_btn(PlotGroup::PartOfWhole))
                    .child(fam_btn(PlotGroup::Evolution))
                    .child(fam_btn(PlotGroup::Flow)),
            );

        let plots = active_group.plots();
        let grid = h_flex().flex_wrap().gap(px(6.0)).children(plots.into_iter().map(|kind| {
            let active = kind == current_kind;
            let wb = self.wb.clone();
            let fg = if active { color::accent_mark() } else { color::text_muted() };
            let hint = kind.hint();
            v_flex()
                .id(SharedString::from(format!("ps-kind-{id}-{}", kind.label())))
                .w(px(90.0))
                .px(px(6.0))
                .py(px(8.0))
                .gap(px(5.0))
                .items_center()
                .justify_center()
                .rounded(px(theme::RADIUS))
                .border_1()
                .border_color(if active { color::accent() } else { gpui::transparent_black() })
                .bg(if active { color::selection() } else { color::raised() })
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
                .child(plot_icons::glyph(kind, 20.0, fg))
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

        section_box(false)
            .child(card_heading("Plot type"))
            .child(family_grid)
            .child(grid)
            .into_any_element()
    }
}
