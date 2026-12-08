//! A panel's frame: its title over its body.

use gpui_kit::component::v_flex;
use gpui_kit::{AnyElement, IntoElement as _, ParentElement as _, Styled as _, div, px};
use kitchen_ui::theme::{self, color};

/// `body` under `title`, spaced as the workbench's panels.
pub fn panel(title: &'static str, body: AnyElement) -> AnyElement {
    v_flex()
        .gap(px(theme::XS))
        .child(div().text_xs().text_color(color::text_muted()).child(title))
        .child(body)
        .into_any_element()
}
