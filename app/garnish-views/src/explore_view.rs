//! Explore workspace: non-destructive Polars table curation, live quick plotting, and embedded
//! a Python console cell beside the data, the table and plots in one dock.

use std::sync::Arc;

use garnish_viewmodels::{
    ArithOp, ColumnValues, CurationOpKind, FilterCmp, LoadedTable,
};
use gpui::assets::IconName;
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::checkbox::Checkbox;
use gpui::component::{Icon, Sizable as _, h_flex, v_flex};
use gpui::{
    App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Task,
    Window, div, px,
};
use kitchen_ui::icons::standard;
use kitchen_ui::table::{Column as UiColumn, TableData, TableEvent, TableView};
use kitchen_ui::theme::{self, color};
use kitchen_ui::widgets::MenuSelect;

use crate::{SharedVm, Workbench, WorkbenchEvent, muted, section_label};


#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ExploreRightTab {
    Plot,
    Ops,
    Code,
}

/// The Explore workspace (replaces legacy Data):
/// - Center: Table & plots in one dock, with `Curated | Raw source` toggle and `+ Add plot…`
/// - Right: Contextual `Plot Settings` (when a plot view is selected), `Ops Pipeline`
///   (non-destructive Polars steps), and embedded `CodeConsole`.
pub struct ExploreWorkspace {
    wb: SharedVm,
    table_view: Entity<TableView>,
    dock: Entity<crate::studio_dock::StudioDock>,
    console: Entity<crate::code_console::CodeConsole>,
    plot_settings: Entity<crate::plot_settings::PlotSettingsPanel>,
    last_selected_view_id: usize,
    shown_key: Option<(u64, bool)>,
    building: Option<Task<()>>,
    show_raw: bool,
    right_tab: Option<ExploreRightTab>,
    selected_op_id: Option<u64>,
    show_add_menu: bool,
}

impl ExploreWorkspace {
    pub fn new(wb: SharedVm, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let table_view = cx.new(|_| TableView::new("explore-table"));
        let dock = cx.new(|cx| crate::studio_dock::StudioDock::new("garnish-explore-dock", wb.clone(), crate::studio_dock::Scope::Free, Some(table_view.clone()), window, cx));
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

        let roles: Vec<Option<SharedString>> =
            loaded.columns.iter().map(|c| Some(garnish_viewmodels::role_label(c.role).into())).collect();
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

fn sample_filter_values(loaded: &LoadedTable, col_name: &str) -> Vec<String> {
    if let Ok(vals) = loaded.table.values(col_name) {
        let mut finite: Vec<f64> = vals.into_iter().flatten().filter(|v| v.is_finite()).collect();
        if finite.is_empty() {
            return vec!["0".into()];
        }
        finite.sort_by(|a, b| a.total_cmp(b));
        let q = |p: f64| {
            let idx = ((finite.len() - 1) as f64 * p).round() as usize;
            format!("{:.2}", finite[idx])
        };
        let mut out = vec![q(0.25), q(0.50), q(0.75)];
        out.dedup();
        out
    } else if let Ok(labels) = loaded.table.labels(col_name) {
        let mut uniq = Vec::new();
        for l in labels {
            if !l.is_empty() && !uniq.contains(&l) {
                uniq.push(l);
                if uniq.len() >= 12 {
                    break;
                }
            }
        }
        if uniq.is_empty() { vec!["value".into()] } else { uniq }
    } else {
        vec!["0".into()]
    }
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

        // ---- Centre: the dock (the table and the plots, arranged and split by dragging) ----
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
                ExploreRightTab::Plot => {
                    div()
                        .id("exp-plot-settings-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p(px(12.0))
                        .child(self.plot_settings.clone())
                        .into_any_element()
                }
                ExploreRightTab::Code => {
                    // Embed the exact kitchen_editor::CodeWorkspace!
                    div().flex_1().min_h_0().w_full().child(self.console.clone()).into_any_element()
                }
                ExploreRightTab::Ops => {
                    let all_col_names: Vec<String> = displayed.columns.iter().map(|c| c.name.clone()).collect();
                    let num_col_names: Vec<String> = displayed.columns.iter().filter(|c| c.is_numeric).map(|c| c.name.clone()).collect();
                    let first_col = all_col_names.first().cloned().unwrap_or_else(|| "species".into());
                    let first_num = num_col_names.first().cloned().unwrap_or_else(|| first_col.clone());
                    let second_num = num_col_names.get(1).cloned().unwrap_or_else(|| first_num.clone());

                    let mut ops_list = v_flex().gap(px(6.0));
                    for (idx, step) in steps.iter().enumerate() {
                        let sid = step.id;
                        let is_sel = self.selected_op_id == Some(sid);
                        let delta = reports.iter().find(|r| r.id == sid).map(|r| r.delta_badge()).unwrap_or_default();
                        let wb_tog = self.wb.clone();
                        let wb_up = self.wb.clone();
                        let wb_dn = self.wb.clone();
                        let wb_rm = self.wb.clone();
                        let me_sel = cx.entity().clone();

                        let mut card = v_flex()
                            .bg(color::raised())
                            .border_1()
                            .border_color(if is_sel { color::accent() } else { color::border() })
                            .rounded(px(theme::RADIUS))
                            .overflow_hidden()
                            .child(
                                h_flex()
                                    .id(SharedString::from(format!("exp-op-hd-{sid}")))
                                    .px(px(8.0))
                                    .py(px(6.0))
                                    .gap(px(6.0))
                                    .items_center()
                                    .cursor_pointer()
                                    .on_click(move |_, _, cx| {
                                        me_sel.update(cx, |m, cx| {
                                            m.selected_op_id = if m.selected_op_id == Some(sid) { None } else { Some(sid) };
                                            cx.notify();
                                        });
                                    })
                                    .child(
                                        Checkbox::new(SharedString::from(format!("exp-op-chk-{sid}")))
                                            .checked(step.enabled)
                                            .on_click(move |_, _, cx| {
                                                wb_tog.update(cx, |w, cx| {
                                                    w.vm.toggle_curation_step(sid);
                                                    cx.notify();
                                                });
                                            }),
                                    )
                                    .child(
                                        div()
                                            .font_family(theme::fonts::MONO)
                                            .text_xs()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_color(if step.enabled { color::text() } else { color::text_muted() })
                                            .child(step.op_name()),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_xs()
                                            .text_color(color::text_muted())
                                            .child(step.summary()),
                                    )
                                    .child(
                                        div()
                                            .px(px(5.0))
                                            .py(px(1.0))
                                            .rounded(px(4.0))
                                            .bg(color::control())
                                            .font_family(theme::fonts::MONO)
                                            .text_xs()
                                            .text_color(color::accent_mark())
                                            .child(delta),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("exp-op-up-{sid}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(Icon::new(IconName::ChevronUp).xsmall())
                                            .on_click(move |_, _, cx| {
                                                wb_up.update(cx, |w, cx| { w.vm.move_curation_step(idx, -1); cx.notify(); });
                                            }),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("exp-op-dn-{sid}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(Icon::new(IconName::ChevronDown).xsmall())
                                            .on_click(move |_, _, cx| {
                                                wb_dn.update(cx, |w, cx| { w.vm.move_curation_step(idx, 1); cx.notify(); });
                                            }),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!("exp-op-rm-{sid}")))
                                            .ghost()
                                            .xsmall()
                                            .icon(Icon::new(IconName::Trash).xsmall())
                                            .on_click(move |_, _, cx| {
                                                wb_rm.update(cx, |w, cx| { w.vm.remove_curation_step(sid); cx.notify(); });
                                            }),
                                    ),
                            );

                        if is_sel {
                            let mut pbox = v_flex()
                                .p(px(8.0))
                                .gap(px(6.0))
                                .bg(color::canvas())
                                .border_t_1()
                                .border_color(color::border());

                            match &step.kind {
                                CurationOpKind::DropNulls { column } | CurationOpKind::FillNullMedian { column } => {
                                    let is_fill = matches!(step.kind, CurationOpKind::FillNullMedian { .. });
                                    let mut opts = vec![SharedString::from("All columns")];
                                    opts.extend(all_col_names.iter().cloned().map(SharedString::from));
                                    let sel_idx = column
                                        .as_deref()
                                        .and_then(|c| all_col_names.iter().position(|n| n == c).map(|i| i + 1))
                                        .unwrap_or(0);
                                    let opts_c = all_col_names.clone();
                                    let wb_u = self.wb.clone();
                                    pbox = pbox.child(
                                        h_flex()
                                            .gap(px(8.0))
                                            .items_center()
                                            .child(muted("Column"))
                                            .child(MenuSelect::new(SharedString::from(format!("exp-p-col-{sid}")), opts, Some(sel_idx), move |i, _, cx| {
                                                let col = if i == 0 { None } else { opts_c.get(i - 1).cloned() };
                                                let kind = if is_fill {
                                                    CurationOpKind::FillNullMedian { column: col }
                                                } else {
                                                    CurationOpKind::DropNulls { column: col }
                                                };
                                                wb_u.update(cx, |w, cx| { w.vm.update_curation_step(sid, kind); cx.notify(); });
                                            })),
                                    );
                                }
                                CurationOpKind::Filter { column, cmp, value } => {
                                    let cols_ss: Vec<SharedString> = all_col_names.iter().cloned().map(SharedString::from).collect();
                                    let c_idx = all_col_names.iter().position(|n| n == column).unwrap_or(0);
                                    let cmp_ss: Vec<SharedString> = FilterCmp::ALL.iter().map(|c| SharedString::from(c.symbol())).collect();
                                    let cmp_idx = FilterCmp::ALL.iter().position(|c| c == cmp).unwrap_or(0);
                                    let mut vals = sample_filter_values(&displayed, column);
                                    if !vals.contains(value) {
                                        vals.insert(0, value.clone());
                                    }
                                    let vals_ss: Vec<SharedString> = vals.iter().cloned().map(SharedString::from).collect();
                                    let v_idx = vals.iter().position(|v| v == value).unwrap_or(0);

                                    let wb_c = self.wb.clone();
                                    let wb_o = self.wb.clone();
                                    let wb_v = self.wb.clone();
                                    let all_c = all_col_names.clone();
                                    let cmp_cur = *cmp;
                                    let val_cur1 = value.clone();
                                    let val_cur2 = value.clone();
                                    let col_cur1 = column.clone();
                                    let col_cur2 = column.clone();
                                    let vals_c = vals.clone();

                                    pbox = pbox
                                        .child(
                                            h_flex()
                                                .gap(px(6.0))
                                                .items_center()
                                                .child(muted("Column"))
                                                .child(MenuSelect::new(SharedString::from(format!("exp-f-col-{sid}")), cols_ss, Some(c_idx), move |i, _, cx| {
                                                    if let Some(c) = all_c.get(i).cloned() {
                                                        wb_c.update(cx, |w, cx| {
                                                            w.vm.update_curation_step(sid, CurationOpKind::Filter { column: c, cmp: cmp_cur, value: val_cur1.clone() });
                                                            cx.notify();
                                                        });
                                                    }
                                                })),
                                        )
                                        .child(
                                            h_flex()
                                                .gap(px(6.0))
                                                .items_center()
                                                .child(muted("Rule"))
                                                .child(MenuSelect::new(SharedString::from(format!("exp-f-op-{sid}")), cmp_ss, Some(cmp_idx), move |i, _, cx| {
                                                    if let Some(&op) = FilterCmp::ALL.get(i) {
                                                        wb_o.update(cx, |w, cx| {
                                                            w.vm.update_curation_step(sid, CurationOpKind::Filter { column: col_cur1.clone(), cmp: op, value: val_cur2.clone() });
                                                            cx.notify();
                                                        });
                                                    }
                                                }))
                                                .child(MenuSelect::new(SharedString::from(format!("exp-f-val-{sid}")), vals_ss, Some(v_idx), move |i, _, cx| {
                                                    if let Some(v) = vals_c.get(i).cloned() {
                                                        wb_v.update(cx, |w, cx| {
                                                            w.vm.update_curation_step(sid, CurationOpKind::Filter { column: col_cur2.clone(), cmp: cmp_cur, value: v });
                                                            cx.notify();
                                                        });
                                                    }
                                                })),
                                        );
                                }
                                CurationOpKind::Sort { column, descending } => {
                                    let cols_ss: Vec<SharedString> = all_col_names.iter().cloned().map(SharedString::from).collect();
                                    let c_idx = all_col_names.iter().position(|n| n == column).unwrap_or(0);
                                    let dirs = vec![SharedString::from("Ascending"), SharedString::from("Descending")];
                                    let d_idx = if *descending { 1 } else { 0 };
                                    let all_c = all_col_names.clone();
                                    let desc_cur = *descending;
                                    let col_cur = column.clone();
                                    let wb_c = self.wb.clone();
                                    let wb_d = self.wb.clone();
                                    pbox = pbox.child(
                                        h_flex()
                                            .gap(px(6.0))
                                            .items_center()
                                            .child(MenuSelect::new(SharedString::from(format!("exp-s-col-{sid}")), cols_ss, Some(c_idx), move |i, _, cx| {
                                                if let Some(c) = all_c.get(i).cloned() {
                                                    wb_c.update(cx, |w, cx| { w.vm.update_curation_step(sid, CurationOpKind::Sort { column: c, descending: desc_cur }); cx.notify(); });
                                                }
                                            }))
                                            .child(MenuSelect::new(SharedString::from(format!("exp-s-dir-{sid}")), dirs, Some(d_idx), move |i, _, cx| {
                                                wb_d.update(cx, |w, cx| { w.vm.update_curation_step(sid, CurationOpKind::Sort { column: col_cur.clone(), descending: i == 1 }); cx.notify(); });
                                            })),
                                    );
                                }
                                CurationOpKind::Mutate { name, left, arith, right } => {
                                    let nums_ss: Vec<SharedString> = num_col_names.iter().cloned().map(SharedString::from).collect();
                                    let l_idx = num_col_names.iter().position(|n| n == left).unwrap_or(0);
                                    let r_idx = num_col_names.iter().position(|n| n == right).unwrap_or(0);
                                    let a_ss: Vec<SharedString> = ArithOp::ALL.iter().map(|a| SharedString::from(a.symbol())).collect();
                                    let a_idx = ArithOp::ALL.iter().position(|a| a == arith).unwrap_or(0);
                                    let n1 = num_col_names.clone();
                                    let n2 = num_col_names.clone();
                                    let nm1 = name.clone();
                                    let nm2 = name.clone();
                                    let nm3 = name.clone();
                                    let l_cur = left.clone();
                                    let l_cur2 = left.clone();
                                    let r_cur = right.clone();
                                    let r_cur2 = right.clone();
                                    let a_cur = *arith;
                                    let wb_l = self.wb.clone();
                                    let wb_a = self.wb.clone();
                                    let wb_r = self.wb.clone();
                                    pbox = pbox.child(
                                        h_flex()
                                            .gap(px(4.0))
                                            .items_center()
                                            .child(MenuSelect::new(SharedString::from(format!("exp-m-l-{sid}")), nums_ss.clone(), Some(l_idx), move |i, _, cx| {
                                                if let Some(c) = n1.get(i).cloned() {
                                                    wb_l.update(cx, |w, cx| { w.vm.update_curation_step(sid, CurationOpKind::Mutate { name: nm1.clone(), left: c, arith: a_cur, right: r_cur.clone() }); cx.notify(); });
                                                }
                                            }))
                                            .child(MenuSelect::new(SharedString::from(format!("exp-m-a-{sid}")), a_ss, Some(a_idx), move |i, _, cx| {
                                                if let Some(&op) = ArithOp::ALL.get(i) {
                                                    wb_a.update(cx, |w, cx| { w.vm.update_curation_step(sid, CurationOpKind::Mutate { name: nm2.clone(), left: l_cur.clone(), arith: op, right: r_cur2.clone() }); cx.notify(); });
                                                }
                                            }))
                                            .child(MenuSelect::new(SharedString::from(format!("exp-m-r-{sid}")), nums_ss, Some(r_idx), move |i, _, cx| {
                                                if let Some(c) = n2.get(i).cloned() {
                                                    wb_r.update(cx, |w, cx| { w.vm.update_curation_step(sid, CurationOpKind::Mutate { name: nm3.clone(), left: l_cur2.clone(), arith: a_cur, right: c }); cx.notify(); });
                                                }
                                            })),
                                    );
                                }
                                CurationOpKind::ZScore { column, .. } => {
                                    let nums_ss: Vec<SharedString> = num_col_names.iter().cloned().map(SharedString::from).collect();
                                    let c_idx = num_col_names.iter().position(|n| n == column).unwrap_or(0);
                                    let n1 = num_col_names.clone();
                                    let wb_z = self.wb.clone();
                                    pbox = pbox.child(
                                        h_flex()
                                            .gap(px(6.0))
                                            .items_center()
                                            .child(muted("Column"))
                                            .child(MenuSelect::new(SharedString::from(format!("exp-z-col-{sid}")), nums_ss, Some(c_idx), move |i, _, cx| {
                                                if let Some(c) = n1.get(i).cloned() {
                                                    let alias = format!("{c}_z");
                                                    wb_z.update(cx, |w, cx| { w.vm.update_curation_step(sid, CurationOpKind::ZScore { column: c, alias }); cx.notify(); });
                                                }
                                            })),
                                    );
                                }
                            }
                            card = card.child(pbox);
                        }

                        ops_list = ops_list.child(card);
                    }

                    let me_add = cx.entity().clone();
                    let add_menu = if self.show_add_menu {
                        let add_item = |id: &'static str, name: &'static str, desc: &'static str, kind: CurationOpKind| {
                            let wb_a = self.wb.clone();
                            let me_a = cx.entity().clone();
                            v_flex()
                                .id(id)
                                .flex_1()
                                .p(px(7.0))
                                .gap(px(2.0))
                                .bg(color::raised())
                                .border_1()
                                .border_color(color::border())
                                .rounded(px(theme::RADIUS))
                                .cursor_pointer()
                                .on_click(move |_, _, cx| {
                                    let new_id = wb_a.update(cx, |w, cx| {
                                        let id = w.vm.add_curation_step(kind.clone());
                                        cx.notify();
                                        id
                                    });
                                    me_a.update(cx, |m, cx| {
                                        m.selected_op_id = Some(new_id);
                                        m.show_add_menu = false;
                                        cx.notify();
                                    });
                                })
                                .child(div().font_family(theme::fonts::MONO).text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(name))
                                .child(muted(desc))
                        };

                        let def_flt_val = sample_filter_values(&displayed, &first_col).into_iter().next().unwrap_or_else(|| "0".into());

                        Some(
                            v_flex()
                                .p(px(8.0))
                                .gap(px(6.0))
                                .bg(color::canvas())
                                .border_1()
                                .border_color(color::border())
                                .rounded(px(theme::RADIUS))
                                .child(section_label("CLEAN"))
                                .child(
                                    h_flex()
                                        .gap(px(6.0))
                                        .child(add_item("exp-add-dn", "drop_nulls", "Remove NaN/null rows", CurationOpKind::DropNulls { column: None }))
                                        .child(add_item("exp-add-fn", "fill_null", "Impute median", CurationOpKind::FillNullMedian { column: None })),
                                )
                                .child(section_label("FILTER & ORDER"))
                                .child(
                                    h_flex()
                                        .gap(px(6.0))
                                        .child(add_item("exp-add-flt", "filter", "Keep matching rows", CurationOpKind::Filter { column: first_col.clone(), cmp: FilterCmp::Ne, value: def_flt_val }))
                                        .child(add_item("exp-add-srt", "sort", "Order by column", CurationOpKind::Sort { column: first_num.clone(), descending: true })),
                                )
                                .child(section_label("TRANSFORM"))
                                .child(
                                    h_flex()
                                        .gap(px(6.0))
                                        .child(add_item("exp-add-mut", "with_columns", "Derived ratio/expr", CurationOpKind::Mutate { name: "derived_ratio".into(), left: first_num.clone(), arith: ArithOp::Div, right: second_num }))
                                        .child(add_item("exp-add-zsc", "zscore", "Standardize column", CurationOpKind::ZScore { column: first_num.clone(), alias: format!("{first_num}_z") })),
                                ),
                        )
                    } else {
                        None
                    };

                    v_flex()
                        .id("exp-ops-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .p(px(10.0))
                        .gap(px(8.0))
                        .child(
                            h_flex()
                                .p(px(8.0))
                                .justify_between()
                                .bg(color::canvas())
                                .border_1()
                                .border_color(color::border())
                                .rounded(px(theme::RADIUS))
                                .child(div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(format!("source · {}", displayed.name)))
                                .child(muted(format!("immutable · {raw_rows} rows"))),
                        )
                        .child(ops_list)
                        .child(
                            Button::new("exp-add-op-btn")
                                .outline()
                                .small()
                                .icon(Icon::new(IconName::Plus).xsmall())
                                .label("Add Polars op")
                                .on_click(move |_, _, cx| {
                                    me_add.update(cx, |m, cx| { m.show_add_menu = !m.show_add_menu; cx.notify(); });
                                }),
                        )
                        .children(add_menu)
                        .into_any_element()
                }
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
