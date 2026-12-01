//! Shared UI primitives used across garnish screens (`pane`, `section_label`, `muted`, `render_table_grid`).

use garnish_viewmodels::TableGrid;
use gpui::assets::IconName;
use gpui::component::tooltip::Tooltip;
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::{
    App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use kitchen_ui::theme::{self, color};

/// Kitchen-style floating rounded icon rail (`44px` wide, `RADIUS_LG`, separated by `PANE_GAP`).
pub(crate) fn kitchen_rail() -> gpui::Div {
    v_flex()
        .w(px(44.0))
        .h_full()
        .flex_none()
        .items_center()
        .p(px(5.0))
        .gap(px(4.0))
        .bg(color::panel())
        .border_1()
        .border_color(color::border())
        .rounded(px(theme::RADIUS_LG))
}

/// Kitchen-style rounded icon button inside `kitchen_rail()` (calm tonal active highlight).
pub(crate) fn kitchen_rail_btn(
    id: &'static str,
    icon: IconName,
    tip: &'static str,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .w(px(34.0))
        .h(px(34.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.0))
        .bg(if active { color::control() } else { gpui::transparent_black() })
        .text_color(if active { color::text() } else { color::text_muted() })
        .cursor_pointer()
        .hover(|d| if active { d } else { d.bg(color::hover()) })
        .tooltip(move |window, cx| Tooltip::new(tip).build(window, cx))
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(Icon::new(icon).small())
}

pub(crate) fn pane(title: impl Into<SharedString>) -> gpui::Div {
    v_flex()
        .gap(px(theme::SM))
        .p(px(theme::LG))
        .bg(color::panel())
        .rounded(px(theme::RADIUS_LG))
        .child(
            div()
                .text_base()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color::text())
                .child(title.into()),
        )
}

pub(crate) fn section_label(label: &'static str) -> gpui::Div {
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color::text_muted())
        .child(label)
}

pub(crate) fn muted(text: impl Into<SharedString>) -> gpui::Div {
    div().text_sm().text_color(color::text_muted()).child(text.into())
}

pub(crate) fn status_dot(dot_color: gpui::Hsla) -> gpui::Div {
    div().w(px(8.0)).h(px(8.0)).rounded_full().bg(dot_color).flex_none()
}

/// Renders a formatted [`TableGrid`] as a clean scrollable data table on `color::canvas()`.
pub(crate) fn render_table_grid(id: &'static str, grid: &TableGrid) -> impl IntoElement {
    let col_w = px(136.0);
    let header_row = h_flex()
        .flex_none()
        .bg(color::raised())
        .border_b_1()
        .border_color(color::border())
        .children(grid.headers.iter().map(|h| {
            div()
                .w(col_w)
                .flex_none()
                .px(px(theme::SM))
                .py(px(6.0))
                .truncate()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color::text())
                .child(h.clone())
        }));

    let body_rows = grid.rows.iter().enumerate().map(|(idx, row)| {
        let row_bg = if idx % 2 == 1 { color::panel() } else { color::canvas() };
        h_flex()
            .flex_none()
            .bg(row_bg)
            .border_b_1()
            .border_color(color::grid())
            .children(row.iter().map(|cell| {
                div()
                    .w(col_w)
                    .flex_none()
                    .px(px(theme::SM))
                    .py(px(5.0))
                    .truncate()
                    .text_xs()
                    .font_family(theme::fonts::MONO)
                    .text_color(color::text())
                    .child(cell.clone())
            }))
    });

    let footer = div()
        .flex_none()
        .px(px(theme::SM))
        .py(px(theme::XS))
        .bg(color::raised())
        .border_t_1()
        .border_color(color::border())
        .text_xs()
        .text_color(color::text_muted())
        .child(format!(
            "Showing {} of {} rows · {} columns",
            grid.rows.len(),
            grid.total_rows,
            grid.headers.len()
        ));

    v_flex()
        .flex_1()
        .min_h(px(160.0))
        .bg(color::canvas())
        .border_1()
        .border_color(color::border())
        .rounded(px(theme::RADIUS_LG))
        .overflow_hidden()
        .child(header_row)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .child(div().id(id).size_full().overflow_y_scroll().child(v_flex().children(body_rows))),
        )
        .child(footer)
}
