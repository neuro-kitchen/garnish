//! Standalone Table Inspector screen.

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Selectable as _, Sizable as _, h_flex, v_flex};
use gpui::{
    AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render, SharedString, Styled as _,
    Window, div, px,
};
use std::sync::Arc;

use garnish_app_viewmodels::kitchen_client::{Caller, Runtime};
use kitchen_table::{Column, Page, RowSource, RowView, TableData, TableEvent, TableView};
use kitchen_ui::theme::{self, color};

use crate::ui::muted;
use crate::{SharedVm, WorkbenchEvent};

/// Data workspace: strictly the interactive Table Inspector.
pub struct DataScreen {
    vm: SharedVm,
    table: Entity<TableView>,
    /// The table shown (its [`garnish_app_viewmodels::LoadedTable::id`]).
    shown: Option<u64>,
}

impl DataScreen {
    pub fn new(vm: SharedVm, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |this, _, cx| {
            this.sync(cx);
            cx.notify();
        })
        .detach();
        let table = cx.new(|_| TableView::new("data-table"));
        let wb = vm.clone();
        cx.subscribe(&table, move |_, t, e: &TableEvent, cx| {
            if let TableEvent::RoleClicked(j) = e {
                let name = t.read(cx).data().columns.get(*j).map(|c| c.name.to_string());
                if let Some(name) = name {
                    wb.update(cx, |w, cx| {
                        w.vm.cycle_column_role(&name);
                        cx.notify();
                    });
                }
            }
        })
        .detach();
        let mut me = Self { vm, table, shown: None };
        me.sync(cx);
        me
    }

    /// Shows another table when one opened: its columns now, its rows asked of the runtime as
    /// they come on screen ([`HandleRows`]).
    fn sync(&mut self, cx: &mut Context<Self>) {
        let (loaded, runtime, caller) = {
            let vm = &self.vm.read(cx).vm;
            (vm.active_table.clone(), vm.runtime(), vm.caller())
        };
        let Some(loaded) = loaded else {
            self.shown = None;
            return;
        };
        let roles: Vec<Option<SharedString>> =
            loaded.columns.iter().map(|c| Some(garnish_app_viewmodels::role_label(c.role).into())).collect();
        self.table.update(cx, |t, cx| t.set_roles(roles, cx));
        if self.shown == Some(loaded.id) {
            return;
        }
        self.shown = Some(loaded.id);
        let columns = columns_of(&loaded);
        let source = Arc::new(HandleRows {
            runtime,
            caller,
            handle: loaded.handle.clone(),
            names: columns.columns.iter().map(|c| c.name.to_string()).collect(),
        });
        self.table.update(cx, |t, cx| t.set_source(columns, loaded.rows(), source, cx));
    }
}

/// A table's columns, no rows: what the table view lays out before rows come.
pub(crate) fn columns_of(loaded: &garnish_app_viewmodels::LoadedTable) -> TableData {
    let columns = loaded
        .columns
        .iter()
        .map(|c| {
            let column = if c.is_numeric {
                Column::numbers(c.name.clone(), Vec::new())
            } else {
                Column::text(c.name.clone(), Vec::new())
            };
            match &c.unit {
                Some(u) => column.unit(u.clone()),
                None => column,
            }
        })
        .collect();
    TableData::new(loaded.name.clone(), columns)
}

/// Rows of a table the runtime holds, asked for by range (`table.range`) as they come on screen.
/// The table view asks off the UI thread, so a page's runtime can answer.
pub(crate) struct HandleRows {
    pub runtime: Arc<dyn Runtime>,
    pub caller: Caller,
    pub handle: String,
    /// The columns' names, by the table view's index.
    pub names: Vec<String>,
}

impl RowSource for HandleRows {
    fn rows(&self, view: &RowView, start: usize, len: usize) -> Result<Page, String> {
        let name = |j: usize| self.names.get(j).cloned().ok_or_else(|| format!("no column {j}"));
        let sort = view.sort.map(|(j, ascending)| name(j).map(|n| (n, !ascending))).transpose()?;
        let only = view.only.clone().map(|(j, v)| name(j).map(|n| (n, v.to_string()))).transpose()?;
        let page = garnish_app_viewmodels::table_rows(
            self.runtime.as_ref(),
            &self.caller,
            &self.handle,
            sort,
            only,
            start,
            len,
        )?;
        Ok(Page { start, total: page.total, data: TableData::from_table("", &page.table), rows: page.rows })
    }
}

impl Render for DataScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vm_ref = &self.vm.read(cx).vm;
        let Some(loaded) = &vm_ref.active_table else {
            let wb_home = self.vm.clone();
            let wb_open = self.vm.clone();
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
                        .child(
                            div()
                                .text_lg()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(color::text())
                                .child("No table open"),
                        )
                        .child(muted("Open a CSV, TSV, Parquet, Arrow or Excel file, or start from an example."))
                        .child(
                            h_flex()
                                .gap(px(theme::SM))
                                .child(Button::new("data-open-file").primary().small().label("Open a table…").on_click(
                                    move |_, _, cx| wb_open.update(cx, |_, cx| cx.emit(WorkbenchEvent::OpenPicker)),
                                ))
                                .child(Button::new("data-open-home").outline().small().label("Samples").on_click(
                                    move |_, _, cx| wb_home.update(cx, |_, cx| cx.emit(WorkbenchEvent::ShowHome)),
                                )),
                        ),
                )
                .into_any_element();
        };
        let title = loaded.name.clone();
        let dims = format!("{} rows · {} columns", loaded.rows(), loaded.columns.len());
        let summary_on = self.table.read(cx).spec().summary;
        let table = self.table.clone();
        let vm_close = self.vm.clone();
        let header = h_flex()
            .flex_none()
            .gap(px(theme::SM))
            .items_center()
            .min_w_0()
            .px(px(theme::XS))
            .child(
                div()
                    .flex_none()
                    .max_w(gpui::relative(0.5))
                    .truncate()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color::text())
                    .child(title),
            )
            .child(div().flex_1().min_w_0().truncate().text_sm().text_color(color::text_muted()).child(dims))
            .child(
                Button::new("data-summary")
                    .ghost()
                    .small()
                    .label("Summary")
                    .selected(summary_on)
                    .tooltip("Show or hide each column's summary")
                    .on_click(move |_, _, cx| table.update(cx, |t, cx| t.toggle_summary(cx))),
            )
            .child(Button::new("data-close-table").outline().small().label("Close table").on_click(move |_, _, cx| {
                vm_close.update(cx, |w, cx| {
                    w.vm.close_table();
                    cx.notify();
                });
            }));
        div()
            .size_full()
            .p(px(theme::PANE_GAP))
            .child(
                v_flex()
                    .size_full()
                    .min_h_0()
                    .gap(px(theme::SM))
                    .p(px(theme::SM))
                    .bg(color::panel())
                    .rounded(px(theme::RADIUS_LG))
                    .child(header)
                    .child(div().flex_1().min_h_0().child(self.table.clone())),
            )
            .into_any_element()
    }
}
