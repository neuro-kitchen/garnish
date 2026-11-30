//! GPUI views for garnish (kitchen decision 0010: views draw only; they never call the runtime).

extern crate gpui_kit as gpui;

use garnish_plot::scene::{Scene, Shape};
use garnish_viewmodels::{AppViewModel, Screen};
use gpui::{Context, IntoElement, ParentElement, Render, Styled, Window, div, px};
use gpui_kit::component::ActiveTheme;
use kitchen_ui::theme::{LG, MD, SM};

/// Renders summary metadata and shapes of a [`Scene`] in a GPUI container.
pub fn figure_preview_panel(scene: Option<&Scene>) -> impl IntoElement {
    let summary = match scene {
        Some(s) => format!("Figure ({:.0} × {:.0} px, {} shapes)", s.width, s.height, s.shapes.len()),
        None => "No active figure — select a table and run a plot op".into(),
    };
    let mut panel = div().flex().flex_col().gap(px(SM)).p(px(LG)).child(summary);
    if let Some(s) = scene {
        let (mut rects, mut lines, mut circles, mut polys) = (0usize, 0usize, 0usize, 0usize);
        for sh in &s.shapes {
            match sh {
                Shape::Rect { .. } => rects += 1,
                Shape::Line { .. } => lines += 1,
                Shape::Circle { .. } => circles += 1,
                Shape::Polygon { .. } => polys += 1,
                Shape::Text { .. } => {}
            }
        }
        panel = panel.child(format!("rects: {rects} · lines: {lines} · points: {circles} · violins/polys: {polys}"));
    }
    panel
}

/// Top-level GPUI window view bound to [`AppViewModel`].
pub struct GarnishWindow {
    pub vm: AppViewModel,
    pub scene: Option<Scene>,
}

impl GarnishWindow {
    pub fn new(vm: AppViewModel) -> Self {
        Self { vm, scene: None }
    }
}

impl Render for GarnishWindow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let workspace_label = format!("garnish — {}", self.vm.workspace.display());
        let ops_count = format!("{} ops available", self.vm.ops.len());
        let screens = Screen::ALL.into_iter().map(|s| {
            let active = s == self.vm.screen;
            div()
                .px(px(10.0))
                .py(px(4.0))
                .child(if active { format!("[{}]", s.title()) } else { s.title().to_string() })
        });
        div()
            .flex()
            .flex_col()
            .size_full()
            .bg(theme.background)
            .text_color(theme.foreground)
            .child(div().flex().flex_row().gap(px(SM)).p(px(SM)).child(workspace_label).children(screens))
            .child(div().flex_1().p(px(MD)).child(figure_preview_panel(self.scene.as_ref())))
            .child(div().p(px(SM)).child(format!("{} · {}", self.vm.status, ops_count)))
    }
}
