//! Shared calm Material 3 Expressive right-side Plot Settings panel for Explore, Statistics, and Figures.
//!
//! Uses borderless tonal sections separated by subtle horizontal hairlines (eliminating nested border cages),
//! quiet neutral chips and segmented tracks, and reserves the Paprika accent for the active plot tile.

mod data_card;
mod plot_type;
mod style_cards;

use garnish_viewmodels::session::Family;
use gpui::assets::IconName;
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::prelude::FluentBuilder as _;
use gpui::{
    AnyElement, App, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription, Window, div, px,
};
use kitchen_ui::theme::{self, color};

use crate::SharedVm;

/// Calm Material 3 Expressive View Settings panel for the currently selected view.
pub struct PlotSettingsPanel {
    pub(super) wb: SharedVm,
    pub(super) active_group: Family,
    last_view_id: usize,
    /// The view edited; none: the selected one.
    target: Option<usize>,
    /// When true (Figures), plots attached to a Statistics analysis lock plot type & Y/X variables
    /// so styling never invalidates the statistical test.
    pub(super) lock_stats_data: bool,
    pub(super) palette_open: bool,
    pub(super) overlays_open: bool,
    pub(super) appearance_open: bool,
    _sub: Subscription,
}

impl PlotSettingsPanel {
    pub fn new(wb: SharedVm, cx: &mut Context<Self>) -> Self {
        Self::with_lock(wb, false, cx)
    }

    pub fn new_for_figures(wb: SharedVm, cx: &mut Context<Self>) -> Self {
        Self::with_lock(wb, true, cx)
    }

    /// The settings of view `id` (a pipeline's Figure node).
    pub fn new_for_view(wb: SharedVm, id: usize, cx: &mut Context<Self>) -> Self {
        let mut me = Self::with_lock(wb, false, cx);
        me.target = Some(id);
        if let Some(v) = me.wb.read(cx).vm.view(id) {
            (me.last_view_id, me.active_group) = (v.id, v.kind.family());
        }
        me
    }

    /// The view edited.
    fn shown<'a>(&self, vm: &'a garnish_viewmodels::AppViewModel) -> Option<&'a garnish_viewmodels::session::ViewDoc> {
        match self.target {
            Some(id) => vm.view(id),
            None => vm.selected_view(),
        }
    }

    fn with_lock(wb: SharedVm, lock_stats_data: bool, cx: &mut Context<Self>) -> Self {
        let (last_view_id, active_group) = {
            let vm = &wb.read(cx).vm;
            match vm.selected_view() {
                Some(v) => (v.id, v.kind.family()),
                None => (0, Family::Distribution),
            }
        };
        let sub = cx.observe(&wb, |this, wb, cx| {
            if let Some(v) = this.shown(&wb.read(cx).vm)
                && v.id != this.last_view_id
            {
                this.last_view_id = v.id;
                this.active_group = v.kind.family();
            }
            cx.notify();
        });
        Self {
            wb,
            active_group,
            last_view_id,
            target: None,
            lock_stats_data,
            palette_open: false,
            overlays_open: true,
            appearance_open: lock_stats_data,
            _sub: sub,
        }
    }
}

/// Calm borderless section separated by a subtle top hairline (when `divider` is true).
pub(super) fn section_box(divider: bool) -> gpui::Div {
    let d = v_flex().w_full().gap(px(8.0));
    if divider {
        d.pt(px(12.0)).border_t_1().border_color(color::border())
    } else {
        d
    }
}

/// Section heading with subtle weight separation.
pub(super) fn card_heading(title: &'static str) -> gpui::Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color::text())
        .child(title)
}

/// Quiet M3 Expressive segmented control track (`surface` track + elevated active pill).
pub(super) fn seg_track() -> gpui::Div {
    h_flex()
        .w_full()
        .p(px(2.0))
        .gap(px(2.0))
        .bg(color::canvas())
        .rounded(px(theme::RADIUS_SM))
}

/// One segment inside `seg_track()`.
pub(super) fn seg_item(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id.into())
        .flex_1()
        .py(px(4.0))
        .px(px(6.0))
        .rounded(px(6.0))
        .bg(if active { color::control() } else { gpui::transparent_black() })
        .text_center()
        .text_xs()
        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .text_color(if active { color::text() } else { color::text_muted() })
        .cursor_pointer()
        .hover(|d| if active { d } else { d.bg(color::hover()) })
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
                .w(px(78.0))
                .truncate()
                .text_xs()
                .text_color(color::text_muted())
                .child(label),
        )
        .child(div().flex_1().min_w_0().child(control))
}

/// Collapsible section header row.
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
        let view = self.shown(&self.wb.read(cx).vm).cloned();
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

        let stats_locked = self.lock_stats_data && view.analysis.is_some();
        let plot_type = (!stats_locked).then(|| self.plot_type_card(&view, cx));
        let data = self.data_card(&view, stats_locked, cx);
        let overlays = self.overlays_card(&view, cx);
        let appearance = self.appearance_card(&view, cx);

        v_flex()
            .w_full()
            .gap(px(12.0))
            .when(stats_locked, |d| {
                d.child(
                    div()
                        .px(px(9.0))
                        .py(px(6.0))
                        .rounded(px(theme::RADIUS_SM))
                        .bg(color::raised())
                        .text_xs()
                        .text_color(color::text_muted())
                        .child("Linked to Statistics · plot type and variables are locked to preserve the test."),
                )
            })
            .children(plot_type)
            .child(data)
            .children(overlays)
            .child(appearance)
            .into_any_element()
    }
}
