//! Figures workspace: left sidebar gallery previewing all generated figures, and right-hand
//! visualization container built on `kitchen_shell::container` (`DockArea`, tabs, splits, and
//! `Arrangement::{Tabs, Horizontal, Vertical, Grid}`).

use garnish_plot::ThemeName;
use garnish_viewmodels::{PlotKind, SavedFigure};
use gpui::base::Placement;
use gpui::base::dock::{DockArea, Panel as BasePanel, PanelEvent};
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::dock::Panel;
use gpui::component::{Sizable as _, h_flex, v_flex};
use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window, div,
    px,
};
use kitchen_shell::container::{self, Arrangement};
use kitchen_ui::theme::{self, color};

use crate::{SharedVm, plot_canvas};

/// One figure panel hosted inside the shared `kitchen_shell::container` `DockArea`.
pub struct FigurePanel {
    pub figure_id: usize,
    title: String,
    scene: garnish_plot::scene::Scene,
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

/// Figures workspace: left preview gallery + right `kitchen_shell::container` dock.
pub struct FiguresScreen {
    vm: SharedVm,
    dock: Entity<DockArea>,
    panels: Vec<Entity<FigurePanel>>,
    arrangement: Arrangement,
}

impl FiguresScreen {
    pub fn new(vm: SharedVm, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |_, _, cx| cx.notify()).detach();
        let dock = container::new_dock("garnish-figures-dock", window, cx);
        let mut screen = Self { vm, dock, panels: Vec::new(), arrangement: Arrangement::Horizontal };
        screen.sync_initial_figure(window, cx);
        screen
    }

    fn sync_initial_figure(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.panels.is_empty() {
            return;
        }
        let first = self.vm.read(cx).vm.figures.first().cloned();
        if let Some(fig) = first {
            self.add_figure_to_dock(&fig, window, cx);
        }
    }

    fn add_figure_to_dock(&mut self, fig: &SavedFigure, window: &mut Window, cx: &mut Context<Self>) {
        let panel = cx.new(|cx| FigurePanel::new(fig, cx));
        let beside = self.panels.last().map(|p| (p.entity_id(), Placement::Right));
        container::add_beside(&self.dock, panel.clone(), beside, window, cx);
        self.panels.push(panel);
        if !self.vm.read(cx).vm.pinned_figures.contains(&fig.id) {
            self.vm.update(cx, |w, cx| {
                w.vm.pinned_figures.push(fig.id);
                cx.notify();
            });
        }
        cx.notify();
    }

    fn set_arrangement(&mut self, how: Arrangement, window: &mut Window, cx: &mut Context<Self>) {
        self.arrangement = how;
        if !self.panels.is_empty() {
            container::arrange(&self.dock, &self.panels, how, window, cx);
        }
        cx.notify();
    }
}

impl Render for FiguresScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_initial_figure(window, cx);
        let vm_ref = &self.vm.read(cx).vm;

        // Left gallery: every generated figure with live mini-preview; click adds to the container
        let gallery_cards: Vec<_> = vm_ref
            .figures
            .iter()
            .map(|fig| {
                let fig_clone = fig.clone();
                let in_dock = self.panels.iter().any(|p| p.read(cx).figure_id == fig.id);
                v_flex()
                    .id(SharedString::from(format!("fig-gallery-{}", fig.id)))
                    .gap(px(theme::XS))
                    .p(px(theme::SM))
                    .bg(color::raised())
                    .border_1()
                    .border_color(if in_dock { color::accent_mark() } else { color::border() })
                    .rounded(px(theme::RADIUS))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.add_figure_to_dock(&fig_clone, window, cx);
                    }))
                    .child(div().h(px(88.0)).w_full().child(plot_canvas::mini_canvas(&fig.scene)))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_center()
                            .gap(px(theme::XS))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::text())
                                    .child(fig.title.clone()),
                            )
                            .child(
                                div()
                                    .flex_none()
                                    .text_xs()
                                    .text_color(if in_dock { color::accent_mark() } else { color::text_muted() })
                                    .child(if in_dock { "+ Split" } else { "+ Add" }),
                            ),
                    )
                    .child(div().text_xs().text_color(color::text_muted()).truncate().child(fig.subtitle.clone()))
            })
            .collect();

        let left_gallery = v_flex()
            .w(px(260.0))
            .flex_none()
            .min_h_0()
            .gap(px(theme::SM))
            .p(px(theme::MD))
            .bg(color::panel())
            .rounded(px(theme::RADIUS_LG))
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::text_muted())
                            .child("GENERATED FIGURES"),
                    )
                    .child(Button::new("fig-add-snapshot").primary().xsmall().label("+ Generate").on_click(
                        cx.listener(|this, _, window, cx| {
                            this.vm.update(cx, |w, cx| {
                                w.vm.add_generated_figure();
                                cx.notify();
                            });
                            let last = this.vm.read(cx).vm.figures.last().cloned();
                            if let Some(fig) = last {
                                this.add_figure_to_dock(&fig, window, cx);
                            }
                        }),
                    )),
            )
            .child(div().flex_1().min_h_0().overflow_hidden().child(
                v_flex().id("fig-gallery-scroll").size_full().gap(px(theme::SM)).overflow_y_scroll().children(
                    if gallery_cards.is_empty() {
                        vec![
                            div()
                                .text_xs()
                                .text_color(color::text_muted())
                                .child("No figures yet. Open a table and click + Generate.")
                                .into_any_element(),
                        ]
                    } else {
                        gallery_cards.into_iter().map(IntoElement::into_any_element).collect()
                    },
                ),
            ));

        // Top controls for generating new figures + arranging the dock container
        let geom_buttons = PlotKind::ALL.into_iter().enumerate().map(|(i, kind)| {
            let selected = vm_ref.plot_kind == kind;
            let vm_c = self.vm.clone();
            let b = Button::new(SharedString::from(format!("fig-geom-{i}"))).xsmall().label(kind.label()).on_click(
                move |_, _, cx| {
                    vm_c.update(cx, |w, cx| {
                        w.vm.set_plot_kind(kind);
                        cx.notify();
                    });
                },
            );
            if selected { b.primary() } else { b.outline() }
        });

        let themes = [
            ("Nature", ThemeName::Nature),
            ("Science", ThemeName::Science),
            ("Cell", ThemeName::Cell),
            ("Minimal", ThemeName::Minimal),
        ];
        let theme_buttons = themes.into_iter().enumerate().map(|(i, (label, t))| {
            let selected = vm_ref.active_theme == t;
            let vm_c = self.vm.clone();
            let b = Button::new(SharedString::from(format!("fig-theme-{i}"))).xsmall().label(label).on_click(
                move |_, _, cx| {
                    vm_c.update(cx, |w, cx| {
                        w.vm.set_figure_theme(t);
                        cx.notify();
                    });
                },
            );
            if selected { b.primary() } else { b.outline() }
        });

        let arr_buttons = Arrangement::ALL.into_iter().enumerate().map(|(i, arr)| {
            let selected = self.arrangement == arr;
            let b = Button::new(SharedString::from(format!("fig-arr-{i}"))).xsmall().label(arr.title()).on_click(
                cx.listener(move |this, _, window, cx| {
                    this.set_arrangement(arr, window, cx);
                }),
            );
            if selected { b.primary() } else { b.outline() }
        });

        let vm_exp = self.vm.clone();
        let export_btn = Button::new("fig-export-svg")
            .outline()
            .xsmall()
            .label("Export SVG")
            .on_click(move |_, _, cx| crate::export_svg(&vm_exp, cx));

        let dock_body = if self.panels.is_empty() {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .bg(color::canvas())
                .border_1()
                .border_color(color::border())
                .rounded(px(theme::RADIUS_LG))
                .text_sm()
                .text_color(color::text_muted())
                .child("Click any figure preview on the left to add it to the visualization container.")
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_h_0()
                .bg(color::canvas())
                .border_1()
                .border_color(color::border())
                .rounded(px(theme::RADIUS_LG))
                .overflow_hidden()
                .child(self.dock.clone())
                .into_any_element()
        };

        let right_container = v_flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .gap(px(theme::SM))
            .p(px(theme::MD))
            .bg(color::panel())
            .rounded(px(theme::RADIUS_LG))
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .flex_wrap()
                    .gap(px(theme::SM))
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap(px(theme::XS))
                            .items_center()
                            .children(geom_buttons)
                            .child(div().w(px(theme::XS)))
                            .children(theme_buttons)
                            .child(div().w(px(theme::XS)))
                            .children(arr_buttons),
                    )
                    .child(export_btn),
            )
            .child(dock_body);

        h_flex().size_full().gap(px(theme::PANE_GAP)).p(px(theme::PANE_GAP)).child(left_gallery).child(right_container)
    }
}
