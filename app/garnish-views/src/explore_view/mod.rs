//! Explore workspace: non-destructive Polars table curation, live plotting, and embedded code console.
//!
//! Split into focused submodules:
//! - `ops_panel`: Polars ops pipeline list, inline parameter editors, and Add-Op catalog menu.

mod ops_panel;

use std::sync::Arc;

use garnish_viewmodels::{ColumnValues, LoadedTable};
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::{
    App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Task,
    Window, div, px,
};
use kitchen_ui::icons::standard;
use kitchen_ui::table::{Column as UiColumn, TableData, TableEvent, TableView};
use kitchen_ui::theme::{self, color};

use crate::{SharedVm, Workbench, WorkbenchEvent, muted};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExploreRightTab {
    Plot,
    Ops,
    Code,
}

/// The Explore workspace:
/// - Center: Table & plots in one dock, with `Curated | Raw source` toggle and `+ Add plot…`
/// - Right: Contextual `Plot Settings`, `Ops Pipeline` (non-destructive Polars steps), and `Code`.
pub struct ExploreWorkspace {
    pub(super) wb: SharedVm,
    table_view: Entity<TableView>,
    dock: Entity<crate::studio_dock::StudioDock>,
    console: Entity<crate::code_console::CodeConsole>,
    plot_settings: Entity<crate::plot_settings::PlotSettingsPanel>,
    last_selected_view_id: usize,
    shown_key: Option<(u64, bool)>,
    building: Option<Task<()>>,
    show_raw: bool,
    right_tab: Option<ExploreRightTab>,
    pub(super) selected_op_id: Option<u64>,
    pub(super) show_add_menu: bool,
}

impl ExploreWorkspace {
    pub fn new(wb: SharedVm, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let table_view = cx.new(|_| TableView::new("explore-table"));
        let dock = cx.new(|cx| {
            crate::studio_dock::StudioDock::new(
                "garnish-explore-dock",
                wb.clone(),
                crate::studio_dock::Scope::Free,
                Some(table_view.clone()),
                window,
                cx,
            )
        });
        let console = cx.new(|cx| crate::code_console::CodeConsole::new(wb.clone(), window, cx));
        let plot_settings = cx.new(|cx| crate::plot_settings::PlotSettingsPanel::new(wb.clone(), cx));
        let last_selected_view_id = wb.read(cx).vm.selected_view_id;
        let wb_role = wb.clone();
        cx.subscribe(&table_view, move |_, t, e: &TableEvent, cx| {
            if let TableEvent::RoleClicked(j) = e {
                let name = t.read(cx).data().columns.get(*j).map(|c| c.name.to_string());
                if let Some(name) = name {
                    wb_role.update(cx, |w, cx| {
                        w.vm.cycle_column_role(&name);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
        cx.observe(&wb, |this, wb, cx| {
            this.sync_table(cx);
            Workbench::refresh_views(&this.wb, cx);
            let sel_id = wb.read(cx).vm.selected_view_id;
            if sel_id != this.last_selected_view_id {
                this.last_selected_view_id = sel_id;
                if wb.read(cx).vm.selected_view().is_some() {
                    this.right_tab = Some(ExploreRightTab::Plot);
                }
            }
            cx.notify();
        })
        .detach();
        let mut me = Self {
            wb,
            table_view,
            dock,
            console,
            plot_settings,
            last_selected_view_id,
            shown_key: None,
            building: None,
            show_raw: false,
            right_tab: Some(ExploreRightTab::Ops),
            selected_op_id: None,
            show_add_menu: false,
        };
        me.sync_table(cx);
        me
    }

    fn displayed_table<'a>(&self, vm: &'a garnish_viewmodels::AppViewModel) -> Option<&'a LoadedTable> {
        if self.show_raw {
            vm.raw_table.as_ref().or(vm.active_table.as_ref())
        } else {
            vm.active_table.as_ref()
        }
    }

    fn sync_table(&mut self, cx: &mut Context<Self>) {
        let loaded = {
            let vm = &self.wb.read(cx).vm;
            self.displayed_table(vm).cloned()
        };
        let key = loaded.as_ref().map(|t| (t.id, self.show_raw));
        if key == self.shown_key {
            return;
        }
        self.shown_key = key;

        let Some(loaded) = loaded else {
            self.building = None;
            return;
        };

        let roles: Vec<Option<SharedString>> = loaded
            .columns
            .iter()
            .map(|c| Some(garnish_viewmodels::role_label(c.role).into()))
            .collect();
        self.table_view.update(cx, |t, cx| t.set_roles(roles, cx));

        let work = cx.background_spawn(async move {
            let columns = loaded
                .column_values()
                .into_iter()
                .map(|(name, unit, vals)| {
                    let c = match vals {
                        ColumnValues::Numbers(v) => UiColumn::numbers(name, v),
                        ColumnValues::Labels(v) => {
                            UiColumn::text(name, v.into_iter().map(|x| x.map(SharedString::from)).collect())
                        }
                    };
                    match unit {
                        Some(u) => c.unit(u),
                        None => c,
                    }
                })
                .collect();
            Arc::new(TableData::new(loaded.name.clone(), columns))
        });

        self.building = Some(cx.spawn(async move |this, cx| {
            let data = work.await;
            let _ = this.update(cx, |me, cx| {
                me.table_view.update(cx, |t, cx| t.set_data(data, cx));
                cx.notify();
            });
        }));
    }
}

fn rail_btn(
    id: &'static str,
    icon: IconName,
    active: bool,
    on_click: impl Fn(&mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let bg = if active { color::accent() } else { gpui::transparent_black() };
    let fg = if active { color::on_accent() } else { color::text_muted() };
    div()
        .id(id)
        .w(px(30.0))
        .h(px(30.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(theme::RADIUS_SM))
        .bg(bg)
        .text_color(fg)
        .cursor_pointer()
        .on_click(move |_, window, cx| on_click(window, cx))
        .child(Icon::new(icon).small())
}

fn seg_btn(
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

impl Render for ExploreWorkspace {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.sync_table(cx);

        let vm_ref = &self.wb.read(cx).vm;
        let Some(displayed) = self.displayed_table(vm_ref).cloned() else {
            let wb_open = self.wb.clone();
            let wb_welcome = self.wb.clone();
            return div()
                .size_full()
                .p(px(theme::PANE_GAP))
                .child(
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .gap(px(theme::MD))
                        .bg(color::panel())
                        .rounded(px(theme::RADIUS_LG))
                        .child(Icon::new(standard::FILE_TABLE).large().text_color(color::text_muted()))
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::text())
                                .child("No table open"),
                        )
                        .child(muted("Open a CSV, TSV, Parquet, Arrow or Zarr table, or start from an example."))
                        .child(
                            h_flex()
                                .gap(px(theme::SM))
                                .child(
                                    div()
                                        .id("exp-open-file")
                                        .px(px(12.0))
                                        .py(px(6.0))
                                        .rounded(px(theme::RADIUS))
                                        .bg(color::accent())
                                        .text_color(color::on_accent())
                                        .text_xs()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .cursor_pointer()
                                        .flex()
                                        .items_center()
                                        .gap(px(6.0))
                                        .on_click(move |_, _, cx| {
                                            wb_open.update(cx, |_, cx| cx.emit(WorkbenchEvent::OpenPicker));
                                        })
                                        .child(Icon::new(standard::OPEN).xsmall())
                                        .child("Open a table…"),
                                )
                                .child(
                                    Button::new("exp-open-welcome")
                                        .outline()
                                        .small()
                                        .label("Examples")
                                        .on_click(move |_, _, cx| {
                                            wb_welcome.update(cx, |_, cx| cx.emit(WorkbenchEvent::ShowWelcome));
                                        }),
                                ),
                        ),
                )
                .into_any_element();
        };

        let raw_rows = vm_ref.raw_table.as_ref().map(|t| t.preview.total_rows).unwrap_or(displayed.preview.total_rows);
        let cur_rows = vm_ref.active_table.as_ref().map(|t| t.preview.total_rows).unwrap_or(displayed.preview.total_rows);
        let active_ops = vm_ref.curation_steps.iter().filter(|s| s.enabled).count();
        let derived_cols = vm_ref.derived_columns.clone();
        let steps = vm_ref.curation_steps.clone();
        let reports = vm_ref.curation_reports.clone();

        // ---- Top Sub-toolbar ----
        let dock_add = self.dock.clone();
        let me_cur = cx.entity().clone();
        let me_raw = cx.entity().clone();
        let wb_reset = self.wb.clone();
        let wb_stats = self.wb.clone();

        let delta_label = if active_ops == 0 {
            format!("{} rows · raw", raw_rows)
        } else {
            let dcols = if derived_cols.is_empty() {
                String::new()
            } else {
                format!(" · +{} col", derived_cols.len())
            };
            format!("{raw_rows} → {cur_rows} rows{dcols}")
        };

        let subbar = h_flex()
            .flex_none()
            .h(px(38.0))
            .px(px(12.0))
            .gap(px(10.0))
            .items_center()
            .bg(color::panel())
            .border_b_1()
            .border_color(color::border())
            .child(
                Button::new("exp-add-plot")
                    .outline()
                    .xsmall()
                    .icon(Icon::new(IconName::Plus).xsmall())
                    .label("Add plot…")
                    .tooltip("Add a plot or the table, or arrange the views")
                    .on_click(move |_, window, cx| dock_add.update(cx, |d, cx| d.open_dialog(window, cx))),
            )
            .child(
                h_flex()
                    .p(px(2.0))
                    .gap(px(2.0))
                    .bg(color::canvas())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS))
                    .child(seg_btn("exp-src-cur", "Curated", None, !self.show_raw, move |_, cx| {
                        me_cur.update(cx, |m, cx| { m.show_raw = false; m.sync_table(cx); cx.notify(); });
                    }))
                    .child(seg_btn("exp-src-raw", "Raw source", None, self.show_raw, move |_, cx| {
                        me_raw.update(cx, |m, cx| { m.show_raw = true; m.sync_table(cx); cx.notify(); });
                    })),
            )
            .child(
                div()
                    .px(px(8.0))
                    .py(px(3.0))
                    .rounded(px(theme::RADIUS_SM))
                    .font_family(theme::fonts::MONO)
                    .text_xs()
                    .text_color(color::text_muted())
                    .child(delta_label),
            )
            .child(div().flex_1())
            .child(
                Button::new("exp-reset-ops")
                    .outline()
                    .xsmall()
                    .icon(Icon::new(IconName::RotateCcw).xsmall())
                    .label("Reset")
                    .on_click(move |_, _, cx| {
                        wb_reset.update(cx, |w, cx| {
                            w.vm.reset_curation();
                            cx.notify();
                        });
                    }),
            )
            .child(
                div()
                    .id("exp-to-stats")
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(theme::RADIUS_SM))
                    .bg(color::accent())
                    .text_color(color::on_accent())
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .gap(px(5.0))
                    .on_click(move |_, _, cx| {
                        wb_stats.update(cx, |_, cx| cx.emit(WorkbenchEvent::ShowStatistics));
                    })
                    .child("Use in Statistics")
                    .child(Icon::new(IconName::ArrowRight).xsmall()),
            );

        // ---- Centre: dock ----
        let center = div().flex_1().min_w_0().h_full().p(px(theme::PANE_GAP)).bg(color::chrome()).child(self.dock.clone());

        // ---- Right Pane: Plot Settings <-> Ops Pipeline <-> Code ----
        let right_pane = self.right_tab.map(|active_tab| {
            let me_tp = cx.entity().clone();
            let me_t1 = cx.entity().clone();
            let me_t2 = cx.entity().clone();

            let tab_bar = h_flex()
                .flex_none()
                .p(px(6.0))
                .gap(px(5.0))
                .border_b_1()
                .border_color(color::border())
                .child(
                    div()
                        .id("exp-rtab-plot")
                        .flex_1()
                        .py(px(5.0))
                        .rounded(px(theme::RADIUS_SM))
                        .bg(if active_tab == ExploreRightTab::Plot { color::selection() } else { gpui::transparent_black() })
                        .border_1()
                        .border_color(if active_tab == ExploreRightTab::Plot { color::accent() } else { gpui::transparent_black() })
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if active_tab == ExploreRightTab::Plot { color::accent_mark() } else { color::text_muted() })
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(4.0))
                        .on_click(move |_, _, cx| me_tp.update(cx, |m, cx| { m.right_tab = Some(ExploreRightTab::Plot); cx.notify(); }))
                        .child(Icon::new(IconName::Palette).xsmall())
                        .child("Plot"),
                )
                .child(
                    div()
                        .id("exp-rtab-ops")
                        .flex_1()
                        .py(px(5.0))
                        .rounded(px(theme::RADIUS_SM))
                        .bg(if active_tab == ExploreRightTab::Ops { color::selection() } else { gpui::transparent_black() })
                        .border_1()
                        .border_color(if active_tab == ExploreRightTab::Ops { color::accent() } else { gpui::transparent_black() })
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if active_tab == ExploreRightTab::Ops { color::accent_mark() } else { color::text_muted() })
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(4.0))
                        .on_click(move |_, _, cx| me_t1.update(cx, |m, cx| { m.right_tab = Some(ExploreRightTab::Ops); cx.notify(); }))
                        .child(Icon::new(standard::PIPELINE).xsmall())
                        .child("Ops"),
                )
                .child(
                    div()
                        .id("exp-rtab-code")
                        .flex_1()
                        .py(px(5.0))
                        .rounded(px(theme::RADIUS_SM))
                        .bg(if active_tab == ExploreRightTab::Code { color::selection() } else { gpui::transparent_black() })
                        .border_1()
                        .border_color(if active_tab == ExploreRightTab::Code { color::accent() } else { gpui::transparent_black() })
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(if active_tab == ExploreRightTab::Code { color::accent_mark() } else { color::text_muted() })
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .gap(px(4.0))
                        .on_click(move |_, _, cx| me_t2.update(cx, |m, cx| { m.right_tab = Some(ExploreRightTab::Code); cx.notify(); }))
                        .child(Icon::new(standard::CODE).xsmall())
                        .child("Code"),
                );

            let content = match active_tab {
                ExploreRightTab::Plot => div()
                    .id("exp-plot-settings-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(12.0))
                    .child(self.plot_settings.clone())
                    .into_any_element(),
                ExploreRightTab::Code => div()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(self.console.clone())
                    .into_any_element(),
                ExploreRightTab::Ops => self.render_ops_panel(&displayed, raw_rows, &steps, &reports, cx),
            };

            let width = if active_tab == ExploreRightTab::Code { px(460.0) } else { px(360.0) };
            v_flex()
                .flex_none()
                .w(width)
                .h_full()
                .bg(color::panel())
                .border_l_1()
                .border_color(color::border())
                .child(tab_bar)
                .child(content)
        });

        // ---- Right Icon Rail ----
        let me_rp = cx.entity().clone();
        let me_ro = cx.entity().clone();
        let me_rc = cx.entity().clone();
        let right_rail = v_flex()
            .flex_none()
            .w(px(40.0))
            .h_full()
            .py(px(8.0))
            .gap(px(6.0))
            .items_center()
            .bg(color::panel())
            .border_l_1()
            .border_color(color::border())
            .child(rail_btn("exp-rail-plot", IconName::Palette, self.right_tab == Some(ExploreRightTab::Plot), move |_, cx| {
                me_rp.update(cx, |m, cx| {
                    m.right_tab = if m.right_tab == Some(ExploreRightTab::Plot) { None } else { Some(ExploreRightTab::Plot) };
                    cx.notify();
                });
            }))
            .child(rail_btn("exp-rail-ops", standard::PIPELINE, self.right_tab == Some(ExploreRightTab::Ops), move |_, cx| {
                me_ro.update(cx, |m, cx| {
                    m.right_tab = if m.right_tab == Some(ExploreRightTab::Ops) { None } else { Some(ExploreRightTab::Ops) };
                    cx.notify();
                });
            }))
            .child(rail_btn("exp-rail-code", standard::CODE, self.right_tab == Some(ExploreRightTab::Code), move |_, cx| {
                me_rc.update(cx, |m, cx| {
                    m.right_tab = if m.right_tab == Some(ExploreRightTab::Code) { None } else { Some(ExploreRightTab::Code) };
                    cx.notify();
                });
            }));

        v_flex()
            .size_full()
            .min_h_0()
            .bg(color::chrome())
            .child(subbar)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_stretch()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .child(center)
                    .children(right_pane)
                    .child(right_rail),
            )
            .into_any_element()
    }
}
