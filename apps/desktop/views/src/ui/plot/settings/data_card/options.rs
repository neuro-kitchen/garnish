//! The plot's own options: bins, stacking.

use garnish_app_viewmodels::session::ViewDoc;
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::{Icon, Sizable as _, h_flex};
use gpui::{Div, IntoElement, ParentElement as _, SharedString, Styled as _, div, px};
use kitchen_ui::theme::{self, color};

use super::super::{PlotSettingsPanel, field_row};

impl PlotSettingsPanel {
    /// `card` with `view`'s options added: a bin count, stacked bars.
    pub(super) fn options_fields(&self, view: &ViewDoc, mut card: Div) -> Div {
        let (id, kind) = (view.id, view.kind);
        if kind.has_bins() {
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

        if kind.can_stack() {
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
        card
    }
}
