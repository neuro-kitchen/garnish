//! The figure sheet's choices: its width, its bottom tab, the chips that pick them.

use gpui::{
    App, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};
use kitchen_ui::theme::{self, color};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum FigBottomTab {
    Summary,
    Results,
    Paper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum JournalWidth {
    OneCol,
    OneHalfCol,
    TwoCol,
}

impl JournalWidth {
    pub(super) const ALL: [Self; 3] = [Self::OneCol, Self::OneHalfCol, Self::TwoCol];
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::OneCol => "1 col",
            Self::OneHalfCol => "1.5 col",
            Self::TwoCol => "2 col",
        }
    }
    pub(super) fn mm(self) -> &'static str {
        match self {
            Self::OneCol => "89 × 61 mm",
            Self::OneHalfCol => "120 × 74 mm",
            Self::TwoCol => "183 × 92 mm",
        }
    }
}

pub(super) fn chip(
    id: impl Into<SharedString>,
    label: impl Into<SharedString>,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let id_s: SharedString = id.into();
    div()
        .id(id_s)
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(theme::RADIUS_SM))
        .border_1()
        .border_color(if active { color::accent_mark() } else { color::border() })
        .bg(if active { color::selection() } else { color::control() })
        .text_xs()
        .font_weight(if active { FontWeight::SEMIBOLD } else { FontWeight::NORMAL })
        .text_color(color::text())
        .cursor_pointer()
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(label.into())
}
