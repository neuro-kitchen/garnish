//! Figures publication studio: 3-column stretched layout matching the approved prototype:
//! Left gallery (`+ New`) | Center artboard + collapsible tabbed bottom panel | Right publication inspector.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use garnish_plot::ThemeName;
use garnish_viewmodels::SavedFigure;
use gpui::assets::IconName;
use gpui::base::Placement;
use gpui::base::dock::{DockArea, Panel as BasePanel, PanelEvent};
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::dock::Panel;
use gpui::component::{Sizable as _, h_flex, v_flex};
use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _,
    StyledImage as _, Window, div, px,
};
use kitchen_shell::container::{self, Arrangement};
use kitchen_ui::theme::{self, color};

use crate::{SharedVm, Workbench, plot_canvas};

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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FigBottomTab {
    Summary,
    Results,
    Paper,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum JournalWidth {
    OneCol,
    OneHalfCol,
    TwoCol,
}

impl JournalWidth {
    const ALL: [Self; 3] = [Self::OneCol, Self::OneHalfCol, Self::TwoCol];
    fn label(self) -> &'static str {
        match self {
            Self::OneCol => "1 col",
            Self::OneHalfCol => "1.5 col",
            Self::TwoCol => "2 col",
        }
    }
    fn mm(self) -> &'static str {
        match self {
            Self::OneCol => "89 × 61 mm",
            Self::OneHalfCol => "120 × 74 mm",
            Self::TwoCol => "183 × 92 mm",
        }
    }
}

fn chip(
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

/// Figures publication workspace.
pub struct FiguresScreen {
    vm: SharedVm,
    dock: Entity<DockArea>,
    panels: Vec<Entity<FigurePanel>>,
    plot_settings: Entity<crate::plot_settings::PlotSettingsPanel>,
    /// Cached rasterized PNG thumbnails per figure id (`(scene_hash, Image)`), so text never overflows.
    thumbs: HashMap<usize, (u64, Arc<gpui::Image>)>,
    settings_open: bool,
    arrangement: Arrangement,
    width: JournalWidth,
    bottom_open: bool,
    bottom_tab: FigBottomTab,
}

impl FiguresScreen {
    pub fn new(vm: SharedVm, window: &mut Window, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |this, _, cx| {
            Workbench::refresh_views(&this.vm, cx);
            this.sync_panel_scenes(cx);
            cx.notify();
        })
        .detach();
        let dock = container::new_dock("garnish-figures-dock", window, cx);
        let plot_settings = cx.new(|cx| crate::plot_settings::PlotSettingsPanel::new_for_figures(vm.clone(), cx));
        let mut screen = Self {
            vm,
            dock,
            panels: Vec::new(),
            plot_settings,
            thumbs: HashMap::new(),
            settings_open: true,
            arrangement: Arrangement::Horizontal,
            width: JournalWidth::OneCol,
            bottom_open: true,
            bottom_tab: FigBottomTab::Summary,
        };
        screen.sync_initial_figure(window, cx);
        screen
    }

    fn thumb_for(&mut self, fig: &SavedFigure) -> Option<Arc<gpui::Image>> {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        fig.scene.background.hash(&mut h);
        fig.scene.font_family.hash(&mut h);
        fig.scene.shapes.len().hash(&mut h);
        fig.subtitle.hash(&mut h);
        format!("{:?}", fig.theme).hash(&mut h);
        let key = h.finish();
        if let Some((cached_key, img)) = self.thumbs.get(&fig.id)
            && *cached_key == key
        {
            return Some(img.clone());
        }
        let svg = garnish_plot::svg::to_svg(&fig.scene, None);
        let png = garnish_plot::export::svg_to_png(&svg, 0.5).ok()?;
        let img = Arc::new(gpui::Image::from_bytes(gpui::ImageFormat::Png, png));
        self.thumbs.insert(fig.id, (key, img.clone()));
        Some(img)
    }

    fn sync_panel_scenes(&mut self, cx: &mut Context<Self>) {
        let figs = self.vm.read(cx).vm.figures.clone();
        for p in &self.panels {
            let fid = p.read(cx).figure_id;
            if let Some(f) = figs.iter().find(|f| f.id == fid) {
                let scene = f.scene.clone();
                p.update(cx, |panel, cx| {
                    panel.scene = scene;
                    cx.notify();
                });
            }
        }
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
        self.vm.update(cx, |w, cx| {
            w.vm.shown_figure = Some(fig.id);
            if !w.vm.pinned_figures.contains(&fig.id) {
                w.vm.pinned_figures.push(fig.id);
            }
            cx.notify();
        });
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

        // ---- Left Gallery Column (rasterized PNG thumbnails — zero text overflow!) ----
        let figures_snapshot = vm_ref.figures.clone();
        let gallery_cards: Vec<_> = figures_snapshot
            .iter()
            .map(|fig| {
                let fig_clone = fig.clone();
                let in_dock = self.panels.iter().any(|p| p.read(cx).figure_id == fig.id);
                let thumb = self.thumb_for(fig);
                let preview: gpui::AnyElement = match thumb {
                    Some(img) => gpui::img(img).w_full().h_full().object_fit(gpui::ObjectFit::Contain).into_any_element(),
                    None => plot_canvas::mini_canvas(&fig.scene).into_any_element(),
                };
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
                    .child(
                        div()
                            .w_full()
                            .h(px(112.0))
                            .rounded(px(theme::RADIUS_SM))
                            .overflow_hidden()
                            .border_1()
                            .border_color(color::border())
                            .child(preview),
                    )
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).truncate().child(fig.title.clone()))
                    .child(div().text_xs().text_color(color::text_muted()).truncate().child(fig.subtitle.clone()))
            })
            .collect();
        let vm_ref = &self.vm.read(cx).vm;

        let left_gallery = v_flex()
            .w(px(238.0))
            .h_full()
            .flex_none()
            .min_h_0()
            .gap(px(theme::SM))
            .p(px(theme::MD))
            .bg(color::panel())
            .border_1()
            .border_color(color::border())
            .rounded(px(theme::RADIUS_LG))
            .overflow_hidden()
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text_muted()).child("FIGURES"))
                    .child(
                        Button::new("fig-add-snapshot")
                            .ghost()
                            .xsmall()
                            .label("+ New")
                            .on_click(cx.listener(|this, _, window, cx| {
                                let last = this.vm.update(cx, |w, cx| {
                                    w.vm.add_generated_figure();
                                    cx.notify();
                                    w.vm.figures.last().cloned()
                                });
                                if let Some(fig) = last {
                                    this.add_figure_to_dock(&fig, window, cx);
                                }
                            })),
                    ),
            )
            .child(
                div().flex_1().min_h_0().overflow_hidden().child(
                    v_flex()
                        .id("fig-gallery-scroll")
                        .size_full()
                        .gap(px(theme::SM))
                        .overflow_y_scroll()
                        .children(if gallery_cards.is_empty() {
                            vec![
                                div()
                                    .text_xs()
                                    .text_color(color::text_muted())
                                    .child("No figures yet. Open a table and click + New.")
                                    .into_any_element(),
                            ]
                        } else {
                            gallery_cards.into_iter().map(IntoElement::into_any_element).collect()
                        }),
                ),
            );

        // ---- Center Artboard + Tabbed Bottom Panel ----
        // The figure shown (the last one opened) and the Statistics view it was made from: its
        // summary is that view's own result
        let shown_view = self
            .panels
            .last()
            .and_then(|p| vm_ref.figures.iter().find(|f| f.id == p.read(cx).figure_id))
            .and_then(|f| f.view_id)
            .and_then(|id| vm_ref.session.views.iter().find(|v| v.id == id).cloned());
        let latest = shown_view.as_ref().and_then(|v| vm_ref.view_result(v.id)).and_then(|r| r.as_ref().ok()).cloned();
        let headline = match (&shown_view, &latest) {
            (_, Some(a)) => a.headline.clone(),
            (Some(_), None) => "Its Statistics view has no test result yet: run it there.".into(),
            (None, _) => "Make this figure from a Statistics view (Make figure) to attach its result.".into(),
        };
        let table_name = vm_ref.active_table.as_ref().map(|t| t.name.clone()).unwrap_or_else(|| "table".into());
        let y_col = shown_view.as_ref().and_then(|v| v.y.clone()).unwrap_or_else(|| "value".into());
        let grp_col = shown_view.as_ref().and_then(|v| v.groups.clone());
        let test_id = shown_view.as_ref().map(|v| v.test_id.clone()).unwrap_or_default();

        let vm_exp = self.vm.clone();
        let top_bar = h_flex()
            .flex_none()
            .h(px(36.0))
            .justify_between()
            .items_center()
            .px(px(theme::MD))
            .bg(color::panel())
            .border_b_1()
            .border_color(color::border())
            .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(format!("{table_name} · {y_col}")))
            .child(
                h_flex()
                    .gap(px(theme::SM))
                    .items_center()
                    .child(div().text_xs().font_family(theme::fonts::MONO).text_color(color::text_muted()).child(format!("{} · {:?}", self.width.mm(), vm_ref.active_theme)))
                    .child(
                        div()
                            .id("fig-export-cta")
                            .px(px(10.0))
                            .py(px(4.0))
                            .rounded(px(theme::RADIUS_SM))
                            .bg(color::accent())
                            .text_color(color::on_accent())
                            .text_xs()
                            .font_weight(FontWeight::SEMIBOLD)
                            .cursor_pointer()
                            .on_click(move |_, _, cx| crate::export_figure(&vm_exp, cx))
                            .child("Export…"),
                    ),
            );

        let artboard = if self.panels.is_empty() {
            div()
                .flex_1()
                .min_h(px(260.0))
                .flex()
                .items_center()
                .justify_center()
                .bg(color::canvas())
                .text_sm()
                .text_color(color::text_muted())
                .child("Click any figure preview on the left to add it to the publication artboard.")
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_h(px(260.0))
                .bg(color::canvas())
                .overflow_hidden()
                .child(self.dock.clone())
                .into_any_element()
        };

        let bottom_panel = if self.bottom_open {
            let me_t1 = cx.entity().downgrade();
            let me_t2 = cx.entity().downgrade();
            let me_t3 = cx.entity().downgrade();
            let me_hide = cx.entity().downgrade();
            let body = match self.bottom_tab {
                FigBottomTab::Summary => v_flex()
                    .gap(px(theme::XS))
                    .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(headline.clone()))
                    .child(div().text_xs().text_color(color::text_muted()).child(format!("Source: {table_name} · {} · {:?}", self.width.mm(), vm_ref.active_theme)))
                    .into_any_element(),
                FigBottomTab::Results => match latest.as_ref().and_then(|e| e.grid.as_ref()) {
                    Some(grid) => crate::render_table_grid("fig-bottom-grid", grid).into_any_element(),
                    None => div().text_xs().text_color(color::text_muted()).child("No result table yet.").into_any_element(),
                },
                FigBottomTab::Paper => {
                    let report = garnish_viewmodels::session::build_paper_report(&table_name, &test_id, &headline, &y_col, grp_col.as_deref());
                    v_flex()
                        .gap(px(theme::SM))
                        .child(div().text_xs().text_color(color::text()).child(report.results_text))
                        .child(div().p(px(theme::SM)).bg(color::raised()).border_1().border_color(color::border()).rounded(px(theme::RADIUS_SM)).text_xs().font_family(theme::fonts::MONO).text_color(color::text_muted()).child(report.cli_command))
                        .into_any_element()
                }
            };
            v_flex()
                .h(px(176.0))
                .flex_none()
                .bg(color::panel())
                .border_t_1()
                .border_color(color::border())
                .child(
                    h_flex()
                        .justify_between()
                        .items_center()
                        .px(px(theme::MD))
                        .py(px(4.0))
                        .bg(color::raised())
                        .border_b_1()
                        .border_color(color::border())
                        .child(
                            h_flex()
                                .gap(px(theme::XS))
                                .child(chip("fig-bt-sum", "Summary", self.bottom_tab == FigBottomTab::Summary, move |_, cx| {
                                    let _ = me_t1.update(cx, |this, cx| { this.bottom_tab = FigBottomTab::Summary; cx.notify(); });
                                }))
                                .child(chip("fig-bt-res", "Results table", self.bottom_tab == FigBottomTab::Results, move |_, cx| {
                                    let _ = me_t2.update(cx, |this, cx| { this.bottom_tab = FigBottomTab::Results; cx.notify(); });
                                }))
                                .child(chip("fig-bt-pap", "For the paper & Code", self.bottom_tab == FigBottomTab::Paper, move |_, cx| {
                                    let _ = me_t3.update(cx, |this, cx| { this.bottom_tab = FigBottomTab::Paper; cx.notify(); });
                                })),
                        )
                        .child(Button::new("fig-bt-hide").ghost().xsmall().label("Hide").on_click(move |_, _, cx| {
                            let _ = me_hide.update(cx, |this, cx| { this.bottom_open = false; cx.notify(); });
                        })),
                )
                .child(div().id("fig-bt-scroll").flex_1().min_h_0().overflow_y_scroll().p(px(theme::MD)).child(body))
                .into_any_element()
        } else {
            let me_show = cx.entity().downgrade();
            h_flex()
                .flex_none()
                .h(px(32.0))
                .justify_between()
                .items_center()
                .px(px(theme::MD))
                .bg(color::raised())
                .border_t_1()
                .border_color(color::border())
                .child(div().text_xs().font_family(theme::fonts::MONO).text_color(color::text_muted()).truncate().child(headline))
                .child(Button::new("fig-bt-show").ghost().xsmall().label("Show details").on_click(move |_, _, cx| {
                    let _ = me_show.update(cx, |this, cx| { this.bottom_open = true; cx.notify(); });
                }))
                .into_any_element()
        };

        let center_col = v_flex()
            .flex_1()
            .h_full()
            .min_w_0()
            .min_h_0()
            .bg(color::panel())
            .border_1()
            .border_color(color::border())
            .rounded(px(theme::RADIUS_LG))
            .overflow_hidden()
            .child(top_bar)
            .child(artboard)
            .child(bottom_panel);

        // ---- Right Contextual Inspector (Global Figure vs View Settings) ----
        let width_chips = JournalWidth::ALL.into_iter().enumerate().map(|(i, w)| {
            let active = self.width == w;
            let me_w = cx.entity().downgrade();
            chip(format!("fig-w-{i}"), w.label(), active, move |_, cx| {
                let _ = me_w.update(cx, |this, cx| { this.width = w; cx.notify(); });
            })
        });
        let theme_chips = [
            ("Nature", ThemeName::Nature),
            ("Science", ThemeName::Science),
            ("Cell", ThemeName::Cell),
            ("Minimal", ThemeName::Minimal),
        ]
        .into_iter()
        .enumerate()
        .map(|(i, (lbl, t))| {
            let active = vm_ref.active_theme == t;
            let wb_t = self.vm.clone();
            chip(format!("fig-th-{i}"), lbl, active, move |_, cx| {
                wb_t.update(cx, |w, cx| { w.vm.set_figure_theme(t); cx.notify(); });
            })
        });
        let arr_chips = Arrangement::ALL.into_iter().enumerate().map(|(i, arr)| {
            let active = self.arrangement == arr;
            let me_a = cx.entity().downgrade();
            chip(format!("fig-arr-{i}"), arr.title(), active, move |window, cx| {
                let _ = me_a.update(cx, |this, cx| this.set_arrangement(arr, window, cx));
            })
        });

        // ---- Merged Single Settings Panel (Journal sheet + Selected plot) ----
        let right_inspector = self.settings_open.then(|| {
            v_flex()
                .w(px(332.0))
                .h_full()
                .flex_none()
                .min_h_0()
                .bg(color::panel())
                .border_1()
                .border_color(color::border())
                .rounded(px(theme::RADIUS_LG))
                .overflow_hidden()
                .child(
                    v_flex()
                        .px(px(14.0))
                        .py(px(10.0))
                        .border_b_1()
                        .border_color(color::border())
                        .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text_muted()).child("SETTINGS"))
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child("Figure & selected plot")),
                )
                .child(
                    div().id("fig-right-scroll").flex_1().min_h_0().overflow_y_scroll().p(px(14.0)).child(
                        v_flex()
                            .w_full()
                            .gap(px(14.0))
                            .child(
                                v_flex()
                                    .gap(px(10.0))
                                    .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child("Journal sheet"))
                                    .child(v_flex().gap(px(4.0)).child(div().text_xs().text_color(color::text_muted()).child("Width")).child(h_flex().flex_wrap().gap(px(4.0)).children(width_chips)))
                                    .child(v_flex().gap(px(4.0)).child(div().text_xs().text_color(color::text_muted()).child("Style")).child(h_flex().flex_wrap().gap(px(4.0)).children(theme_chips)))
                                    .child(v_flex().gap(px(4.0)).child(div().text_xs().text_color(color::text_muted()).child("Arrange")).child(h_flex().flex_wrap().gap(px(4.0)).children(arr_chips))),
                            )
                            .child(
                                v_flex()
                                    .pt(px(12.0))
                                    .border_t_1()
                                    .border_color(color::border())
                                    .child(self.plot_settings.clone()),
                            ),
                    ),
                )
        });

        // ---- Kitchen Floating Rounded Right Icon Rail ----
        let me_rs = cx.entity().downgrade();
        let right_rail = crate::ui::kitchen_rail().child(crate::ui::kitchen_rail_btn(
            "fig-rail-settings",
            IconName::SlidersHorizontal,
            "Figure & plot settings",
            self.settings_open,
            move |_, cx| {
                let _ = me_rs.update(cx, |this, cx| {
                    this.settings_open = !this.settings_open;
                    cx.notify();
                });
            },
        ));

        // Floating rounded Kitchen shell layout
        div()
            .flex()
            .flex_row()
            .items_stretch()
            .size_full()
            .p(px(theme::PANE_GAP))
            .gap(px(theme::PANE_GAP))
            .bg(color::chrome())
            .child(left_gallery)
            .child(center_col)
            .children(right_inspector)
            .child(right_rail)
    }
}
