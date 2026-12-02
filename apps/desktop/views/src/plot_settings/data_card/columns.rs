//! The `columns` input: the chosen measures as chips, with a menu to add one.

use garnish_viewmodels::session::ViewDoc;
use gpui::assets::IconName;
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::prelude::FluentBuilder as _;
use gpui::{AnyElement, InteractiveElement as _, IntoElement, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, div, px};
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::MenuSelect;

use super::super::PlotSettingsPanel;

impl PlotSettingsPanel {
    /// Chips of `view`'s columns (removable while more than one is left) and a menu of `num_names`
    /// not chosen yet.
    pub(super) fn columns_field(&self, view: &ViewDoc, num_names: &[String]) -> AnyElement {
        let id = view.id;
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

        v_flex()
            .w_full()
            .gap(px(5.0))
            .child(div().text_xs().text_color(color::text_muted()).child("Columns"))
            .child(chips)
            .children(add_col_control)
            .into_any_element()
    }
}
