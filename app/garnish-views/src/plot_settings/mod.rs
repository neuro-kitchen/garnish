//! Shared Material 3 Expressive right-side Plot Settings panel for both Explore and Statistics.
//!
//! Split into focused submodules:
//! - `plot_type`: R Graph Gallery family selector + vector icon grid.
//! - `data_card`: Plot-aware data & aesthetics controls (X/Y/Z 3D, multi-Y, Groups, Colour, Size, Bins, Stacked).
//! - `style_cards`: Collapsible Overlays & Appearance (global style) cards.

mod data_card;
mod plot_type;
mod style_cards;

use garnish_viewmodels::session::PlotGroup;
use gpui::assets::IconName;
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use kitchen_ui::theme::{self, color};

use crate::SharedVm;

/// Material 3 Expressive Plot Settings panel for the currently selected plot view.
pub struct PlotSettingsPanel {
    pub(super) wb: SharedVm,
    /// Active family tab in the Plot Type gallery (auto-synced when switching views).
    pub(super) active_group: PlotGroup,
    /// Last selected view ID (to sync `active_group` when user selects another plot card).
    last_view_id: usize,
    /// Progressive disclosure: Overlays card open state.
    pub(super) overlays_open: bool,
    /// Progressive disclosure: Appearance card open state (collapsed by default).
    pub(super) appearance_open: bool,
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
pub(super) fn m3_card() -> gpui::Div {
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
pub(super) fn card_heading(title: &'static str) -> gpui::Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color::text())
        .child(title)
}

/// Paprika tonal segmented pill (replaces harsh solid white `Button::primary()`).
pub(super) fn tonal_pill(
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
pub(super) fn field_row(label: &'static str, control: AnyElement) -> gpui::Div {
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
pub(super) fn collapsible_header(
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
