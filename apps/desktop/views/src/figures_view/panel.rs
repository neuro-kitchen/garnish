//! One figure on the artboard.

use garnish_viewmodels::SavedFigure;
use gpui::base::dock::{Panel as BasePanel, PanelEvent};
use gpui::component::dock::Panel;
use gpui::{
    App, Context, EventEmitter, FocusHandle, Focusable, IntoElement, ParentElement as _, Render, Styled as _, Window,
    div, px,
};

use kitchen_ui::theme::{self, color};

use crate::plot_canvas;

/// One figure panel hosted inside the shared `kitchen_shell::container` `DockArea`.
pub struct FigurePanel {
    pub figure_id: usize,
    title: String,
    pub(super) scene: garnish_plot::scene::Scene,
    focus: FocusHandle,
}

impl FigurePanel {
    pub fn new(fig: &SavedFigure, cx: &mut Context<Self>) -> Self {
        Self { figure_id: fig.id, title: fig.title.clone(), scene: fig.scene.clone(), focus: cx.focus_handle() }
    }
}

impl EventEmitter<PanelEvent> for FigurePanel {}
impl Focusable for FigurePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}
impl BasePanel for FigurePanel {
    fn panel_name(&self) -> &'static str {
        "FigurePanel"
    }
}
impl Panel for FigurePanel {
    fn title(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().max_w(px(260.0)).truncate().child(self.title.clone())
    }
}
impl Render for FigurePanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full().p(px(theme::XS)).bg(color::panel()).child(plot_canvas::scene_canvas(&self.scene))
    }
}
