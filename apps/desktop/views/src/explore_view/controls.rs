//! The segmented button of Explore's toolbar.

use gpui::assets::IconName;
use gpui::component::{Icon, Sizable as _};
use gpui::{
    App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _,
    Styled as _, Window, div, px,
};
use kitchen_ui::theme::{self, color};

pub(super) fn seg_btn(
    id: &'static str,
    label: &'static str,
    icon: Option<IconName>,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let mut d = div()
        .id(id)
        .px(px(9.0))
        .py(px(4.0))
        .rounded(px(theme::RADIUS_SM))
        .text_xs()
        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
        .bg(if active { color::accent() } else { gpui::transparent_black() })
        .text_color(if active { color::on_accent() } else { color::text_muted() })
        .cursor_pointer()
        .flex()
        .items_center()
        .gap(px(4.0))
        .on_click(move |_, window, cx| on_click(window, cx));
    if let Some(ic) = icon {
        d = d.child(Icon::new(ic).xsmall());
    }
    d.child(label)
}
