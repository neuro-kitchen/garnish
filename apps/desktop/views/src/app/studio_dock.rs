//! The dock Explore and Statistics show their table and plots in (dsp-kitchen's and lucem's
//! container): every plot a view, the table a view; drag a view's tab to split it left, right, up
//! or down of another, or into its tabs. "+ Add plot…" opens kitchen's "Add view or container"
//! dialog: arrange every view (tabs, side by side, stacked, grid) or add a plot (or the table).
//!
//! The plots are the session's Statistics views, so a plot made in Explore is in Statistics with
//! its test, and the other way round. Closing a plot's tab removes the view.

use std::collections::HashMap;

use garnish_app_viewmodels::session::PlotKind;
use gpui::assets::IconName;
use gpui::base::Placement;
use gpui::base::dock::{DockArea, Panel as BasePanel, PanelEvent};
use gpui::component::button::Button;
use gpui::component::dock::Panel;
use gpui::{
    AnyElement, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, MouseButton, ParentElement as _, Render, Styled as _, Subscription, WeakEntity, Window, div, px,
};
use kitchen_shell::container::{self, AddViewDialog, Arrangement, DialogEvent, ViewOption};
use kitchen_table::TableView;
use kitchen_ui::theme::{self, color};

use crate::SharedVm;

/// A plot kind's icon in the dialog and the tab.
pub fn kind_icon(kind: PlotKind) -> IconName {
    match kind {
        PlotKind::Histogram | PlotKind::Waffle => IconName::ChartColumn,
        PlotKind::Box | PlotKind::Lollipop => IconName::ChartCandlestick,
        PlotKind::Violin
        | PlotKind::Density
        | PlotKind::Ridgeline
        | PlotKind::Area
        | PlotKind::StackedArea
        | PlotKind::Streamchart => IconName::ChartSpline,
        PlotKind::Beeswarm
        | PlotKind::Parallel
        | PlotKind::Radar
        | PlotKind::Dendrogram
        | PlotKind::Network
        | PlotKind::Sankey
        | PlotKind::Chord
        | PlotKind::Arc
        | PlotKind::EdgeBundling => IconName::ChartNoAxesCombined,
        PlotKind::Scatter
        | PlotKind::Bubble
        | PlotKind::Qq
        | PlotKind::Density2d
        | PlotKind::CircularPacking
        | PlotKind::Wordcloud => IconName::ChartScatter,
        PlotKind::Bar
        | PlotKind::GroupedStackedBar
        | PlotKind::CircularBar
        | PlotKind::Treemap
        | PlotKind::Pie
        | PlotKind::Doughnut => IconName::ChartColumnBig,
        PlotKind::Heatmap | PlotKind::Correlogram => IconName::Table,
        PlotKind::Line | PlotKind::ConnectedScatter | PlotKind::TimeSeries => IconName::ChartLine,
    }
}

/// Which plots a dock shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Scope {
    /// The free plots (Explore): any kind of any columns.
    Free,
    /// The selected analysis's plots (Statistics): the kinds it allows, drawing its inputs.
    Analysis,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Slot {
    Table,
    View(usize),
}

/// The dock and its views.
pub struct StudioDock {
    wb: SharedVm,
    scope: Scope,
    dock: Entity<DockArea>,
    /// The table view (Explore), shown as one of the views.
    table: Option<Entity<TableView>>,
    table_shown: bool,
    panels: HashMap<Slot, Entity<StudioPanel>>,
    order: Vec<Slot>,
    dialog: Option<(Entity<AddViewDialog>, Subscription)>,
    _sub: Subscription,
}

impl StudioDock {
    /// A dock of the session's plots (and `table`, when given).
    pub fn new(
        id: &'static str,
        wb: SharedVm,
        scope: Scope,
        table: Option<Entity<TableView>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let dock = container::new_dock(id, window, cx);
        let sub = cx.observe_in(&wb, window, |this, _, window, cx| this.sync(window, cx));
        let mut me = Self {
            wb,
            scope,
            dock,
            table_shown: table.is_some(),
            table,
            panels: HashMap::new(),
            order: Vec::new(),
            dialog: None,
            _sub: sub,
        };
        me.sync(window, cx);
        me
    }

    /// One panel per view the session has (new ones beside the last), none for removed ones.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut want: Vec<Slot> = Vec::new();
        if self.table.is_some() && self.table_shown {
            want.push(Slot::Table);
        }
        let vm = &self.wb.read(cx).vm;
        let selected = vm.selected_analysis().map(|a| a.id);
        want.extend(
            vm.session
                .views
                .iter()
                .filter(|v| match self.scope {
                    Scope::Free => v.analysis.is_none(),
                    Scope::Analysis => v.analysis.is_some() && v.analysis == selected,
                })
                .map(|v| Slot::View(v.id)),
        );
        // Gone: out of the dock
        for slot in self.order.clone() {
            if !want.contains(&slot)
                && let Some(p) = self.panels.remove(&slot)
            {
                self.order.retain(|s| *s != slot);
                self.dock.update(cx, |d, cx| d.remove_panel(p, window, cx));
            }
        }
        // New: beside the last one (right of the first, then under)
        for slot in want {
            if self.panels.contains_key(&slot) {
                continue;
            }
            let me = cx.entity().downgrade();
            let panel = cx.new(|cx| StudioPanel::new(me, slot, cx));
            let beside = self
                .order
                .last()
                .and_then(|s| self.panels.get(s))
                .map(|p| (p.entity_id(), if self.order.len() == 1 { Placement::Right } else { Placement::Bottom }));
            container::add_beside(&self.dock, panel.clone(), beside, window, cx);
            self.panels.insert(slot, panel);
            self.order.push(slot);
        }
        cx.notify();
    }

    /// The plot kinds the dialog offers: every R Graph Gallery plot, with the selected analysis's
    /// recommended plots listed first in Statistics.
    fn kinds(&self, cx: &gpui::App) -> Vec<PlotKind> {
        match self.scope {
            Scope::Free => PlotKind::ALL.to_vec(),
            Scope::Analysis => {
                let mut out = self
                    .wb
                    .read(cx)
                    .vm
                    .selected_analysis()
                    .map(|a| garnish_app_viewmodels::analysis::plot_kinds(&a.op))
                    .unwrap_or_default();
                for kind in PlotKind::ALL {
                    if !out.contains(&kind) {
                        out.push(kind);
                    }
                }
                out
            }
        }
    }

    /// The options of the dialog: the table (Explore), then the plot kinds.
    fn options(&self, cx: &gpui::App) -> Vec<ViewOption> {
        let mut out = Vec::new();
        if self.table.is_some() {
            let t = ViewOption::new("Table", IconName::Table, "The rows, with each column's summary");
            out.push(if self.table_shown { t.unavailable("Already shown") } else { t });
        }
        out.extend(self.kinds(cx).into_iter().map(|k| ViewOption::new(k.label(), kind_icon(k), k.hint())));
        out
    }

    /// Opens "Add view or container".
    pub fn open_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let options = self.options(cx);
        let kinds = self.kinds(cx);
        let dialog = cx.new(|cx| AddViewDialog::new(options, !self.order.is_empty(), window, cx));
        let sub = cx.subscribe_in(&dialog, window, move |this, _, e: &DialogEvent, window, cx| {
            this.dialog = None;
            match *e {
                DialogEvent::Arrange(how) => this.arrange(how, window, cx),
                DialogEvent::Add(i) => {
                    let first_plot = usize::from(this.table.is_some());
                    if i < first_plot {
                        this.table_shown = true;
                        this.sync(window, cx);
                    } else if let Some(kind) = kinds.get(i - first_plot).copied() {
                        let scope = this.scope;
                        this.wb.update(cx, |w, cx| {
                            match (scope, w.vm.selected_analysis().map(|a| a.id)) {
                                (Scope::Analysis, Some(a)) => w.vm.add_analysis_plot(a, kind),
                                _ => w.vm.add_stat_view(kind),
                            }
                            cx.notify();
                        });
                    }
                }
                DialogEvent::Close => {}
            }
            cx.notify();
        });
        self.dialog = Some((dialog, sub));
        cx.notify();
    }

    /// Lays every view out as `how`, in order.
    pub fn arrange(&mut self, how: Arrangement, window: &mut Window, cx: &mut Context<Self>) {
        let panels: Vec<Entity<StudioPanel>> = self.order.iter().filter_map(|s| self.panels.get(s).cloned()).collect();
        if panels.is_empty() {
            return;
        }
        let layout = container::arranged(&panels, how, cx);
        self.dock.update(cx, |d, cx| d.set_center(layout, window, cx));
    }

    /// A view's tab was closed: the table hides, a plot's view goes.
    fn removed(&mut self, slot: Slot, cx: &mut Context<Self>) {
        self.panels.remove(&slot);
        self.order.retain(|s| *s != slot);
        match slot {
            Slot::Table => self.table_shown = false,
            Slot::View(id) => self.wb.update(cx, |w, cx| {
                w.vm.remove_view(id);
                cx.notify();
            }),
        }
        cx.notify();
    }

    fn body(&self, slot: Slot, cx: &mut Context<Self>) -> AnyElement {
        match slot {
            Slot::Table => self.table.clone().map(|t| t.into_any_element()).unwrap_or_else(|| div().into_any_element()),
            Slot::View(id) => {
                let vm = &self.wb.read(cx).vm;
                let selected = vm.selected_view().map(|v| v.id) == Some(id);
                let plot: AnyElement = match vm.view_output(id) {
                    Some(o) if o.scene.is_some() => {
                        crate::ui::plot::canvas::scene_canvas(o.scene.as_ref().expect("scene")).into_any_element()
                    }
                    Some(o) => div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .px(px(theme::LG))
                        .text_sm()
                        .text_color(color::text_muted())
                        .child(o.error.clone().unwrap_or_else(|| "Nothing to draw yet".into()))
                        .into_any_element(),
                    None => div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .text_color(color::text_muted())
                        .child("Drawing…")
                        .into_any_element(),
                };
                let analysis = vm.session.views.iter().find(|v| v.id == id).and_then(|v| v.analysis);
                let result = match analysis {
                    Some(a) => vm.analysis_result(a),
                    None => vm.view_result(id),
                };
                let footer = match result {
                    Some(Ok(e)) => Some((e.headline.clone(), color::text())),
                    Some(Err(e)) => Some((format!("Failed: {e}"), color::danger())),
                    None if analysis.is_some() => {
                        Some(("Not run yet — press Run on the left".to_string(), color::text_muted()))
                    }
                    None => None,
                };
                let wb = self.wb.clone();
                gpui::prelude::FluentBuilder::when(
                    gpui::component::v_flex()
                        .size_full()
                        .bg(color::canvas())
                        .on_mouse_down(MouseButton::Left, move |_, _, cx| {
                            wb.update(cx, |w, cx| {
                                if w.vm.selected_view_id != id {
                                    w.vm.selected_view_id = id;
                                    cx.notify();
                                }
                            });
                        })
                        .child(div().flex_1().min_h_0().p(px(theme::XS)).child(plot))
                        .children(footer.map(|(text, fg)| {
                            div()
                                .flex_none()
                                .px(px(theme::MD))
                                .py(px(5.0))
                                .bg(color::raised())
                                .border_t_1()
                                .border_color(color::border())
                                .text_xs()
                                .font_family(theme::fonts::MONO)
                                .text_color(fg)
                                .truncate()
                                .child(text)
                        })),
                    selected,
                    |d| d.border_t_2().border_color(color::accent_mark()),
                )
                .into_any_element()
            }
        }
    }
}

impl Render for StudioDock {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .relative()
            .size_full()
            .min_h_0()
            .child(self.dock.clone())
            .children(self.dialog.as_ref().map(|(d, _)| d.clone()))
    }
}

/// One view in the dock.
pub struct StudioPanel {
    owner: WeakEntity<StudioDock>,
    slot: Slot,
    focus: FocusHandle,
    watching: Option<Subscription>,
}

impl StudioPanel {
    fn new(owner: WeakEntity<StudioDock>, slot: Slot, cx: &mut Context<Self>) -> Self {
        Self { owner, slot, focus: cx.focus_handle(), watching: None }
    }

    fn view_id(&self) -> Option<usize> {
        match self.slot {
            Slot::View(id) => Some(id),
            Slot::Table => None,
        }
    }
}

impl Render for StudioPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else { return div().into_any_element() };
        if self.watching.is_none() {
            let wb = owner.read(cx).wb.clone();
            self.watching = Some(cx.observe(&wb, |_, _, cx| cx.notify()));
        }
        let slot = self.slot;
        let body = owner.update(cx, |o, cx| o.body(slot, cx));
        div().id("studio-panel").track_focus(&self.focus).size_full().bg(color::panel()).child(body).into_any_element()
    }
}

impl EventEmitter<PanelEvent> for StudioPanel {}

impl Focusable for StudioPanel {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

impl BasePanel for StudioPanel {
    fn panel_name(&self) -> &'static str {
        "garnish.studio"
    }

    /// Every view closes, as long as one stays.
    fn closable(&self, cx: &gpui::App) -> bool {
        self.owner.upgrade().is_some_and(|o| o.read(cx).order.len() > 1)
    }

    fn on_removed(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let (owner, slot) = (self.owner.clone(), self.slot);
        cx.defer(move |cx| {
            let _ = owner.update(cx, |o, cx| o.removed(slot, cx));
        });
    }
}

impl Panel for StudioPanel {
    fn zoom_control(&self, _: &gpui::App) -> Option<gpui::component::dock::PanelControl> {
        Some(gpui::component::dock::PanelControl::Toolbar)
    }

    /// The plot kinds (a click switches this view's plot), then "+" (add or arrange).
    fn toolbar_buttons(&mut self, _: &mut Window, cx: &mut Context<Self>) -> Option<Vec<Button>> {
        let owner = self.owner.clone();
        let add = {
            let owner = owner.clone();
            move |window: &mut Window, cx: &mut gpui::App| {
                let _ = owner.update(cx, |o, cx| o.open_dialog(window, cx));
            }
        };
        Some(match self.view_id() {
            None => container::tab_buttons(
                "studio-table",
                &[ViewOption::new("Table", IconName::Table, "The rows, with each column's summary")],
                Some(0),
                |_, _, _| {},
                add,
            ),
            Some(id) => {
                let wb = owner.upgrade().map(|o| o.read(cx).wb.clone());
                let current_kind =
                    wb.as_ref().and_then(|wb| wb.read(cx).vm.session.views.iter().find(|v| v.id == id).map(|v| v.kind));
                // Keep the compact tab toolbar focused on the current plot's family (5-7 glyphs);
                // all 36 R Graph Gallery plots are available in the right Plot Settings panel & Add dialog.
                let kinds: Vec<PlotKind> = match current_kind {
                    Some(k) => k.family().plots(),
                    None => wb.as_ref().map(|wb| wb.read(cx).vm.allowed_plots(id)).unwrap_or_default(),
                };
                let current = current_kind.and_then(|k| kinds.iter().position(|x| *x == k));
                let options: Vec<ViewOption> =
                    kinds.iter().map(|k| ViewOption::new(k.label(), kind_icon(*k), k.hint())).collect();
                container::tab_buttons(
                    &format!("studio-view-{id}"),
                    &options,
                    current,
                    move |i, _, cx| {
                        if let (Some(wb), Some(kind)) = (wb.clone(), kinds.get(i).copied()) {
                            wb.update(cx, |w, cx| {
                                w.vm.edit_view(id, move |v| {
                                    v.kind = kind;
                                    if kind.numeric_x() && v.x.is_none() {
                                        v.x = v.columns.iter().find(|c| Some(*c) != v.y.as_ref()).cloned();
                                    }
                                });
                                w.vm.selected_view_id = id;
                                cx.notify();
                            });
                        }
                    },
                    add,
                )
            }
        })
    }

    fn title(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let text = match (self.slot, self.owner.upgrade()) {
            (Slot::Table, _) => "Table".to_string(),
            (Slot::View(id), Some(o)) => o
                .read(cx)
                .wb
                .read(cx)
                .vm
                .session
                .views
                .iter()
                .find(|v| v.id == id)
                .map(|v| v.title())
                .unwrap_or_default(),
            _ => String::new(),
        };
        div().max_w(px(260.)).truncate().child(text)
    }
}
