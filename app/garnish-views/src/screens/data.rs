//! Standalone Table Inspector screen.

use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Selectable as _, Sizable as _, h_flex, v_flex};
use gpui::{
    AppContext as _, Context, Entity, FontWeight, IntoElement, ParentElement as _, Render, SharedString,
    Styled as _, Window, div, px,
};
use kitchen_ui::theme::{self, color};

use crate::ui::muted;
use crate::{SharedVm, WorkbenchEvent};

/// Data workspace: strictly the interactive Table Inspector.
pub struct DataScreen {
    vm: SharedVm,
    table: Entity<kitchen_ui::table::TableView>,
    /// The table shown (its [`garnish_viewmodels::LoadedTable::id`]).
    shown: Option<u64>,
    building: Option<gpui::Task<()>>,
}

impl DataScreen {
    pub fn new(vm: SharedVm, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |this, _, cx| {
            this.sync(cx);
            cx.notify();
        })
        .detach();
        let table = cx.new(|_| kitchen_ui::table::TableView::new("data-table"));
        let wb = vm.clone();
        cx.subscribe(&table, move |_, t, e: &kitchen_ui::table::TableEvent, cx| {
            if let kitchen_ui::table::TableEvent::RoleClicked(j) = e {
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
        let mut me = Self { vm, table, shown: None, building: None };
        me.sync(cx);
        me
    }

    /// Builds the table view's columns off the UI thread when another table opened.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let loaded = self.vm.read(cx).vm.active_table.clone();
        let Some(loaded) = loaded else {
            self.shown = None;
            return;
        };
        let roles: Vec<Option<SharedString>> =
            loaded.columns.iter().map(|c| Some(garnish_viewmodels::role_label(c.role).into())).collect();
        self.table.update(cx, |t, cx| t.set_roles(roles, cx));
        if self.shown == Some(loaded.id) {
            return;
        }
        self.shown = Some(loaded.id);
        let work = cx.background_executor().spawn(async move {
            use kitchen_ui::table::{Column, TableData};
            let columns = loaded
                .column_values()
                .into_iter()
                .map(|(name, unit, values)| {
                    let c = match values {
                        garnish_viewmodels::ColumnValues::Numbers(v) => Column::numbers(name, v),
                        garnish_viewmodels::ColumnValues::Labels(v) => {
                            Column::text(name, v.into_iter().map(|x| x.map(SharedString::from)).collect())
                        }
                    };
                    match unit {
                        Some(u) => c.unit(u),
                        None => c,
                    }
                })
                .collect();
            std::sync::Arc::new(TableData::new(loaded.name.clone(), columns))
        });
        self.building = Some(cx.spawn(async move |this, cx| {
            let data = work.await;
            let _ = this.update(cx, |me, cx| {
                me.table.update(cx, |t, cx| t.set_data(data, cx));
                me.sync(cx);
                cx.notify();
            });
        }));
    }
}

impl Render for DataScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vm_ref = &self.vm.read(cx).vm;
        let Some(loaded) = &vm_ref.active_table else {
            let wb_welcome = self.vm.clone();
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
                                .child(Button::new("data-open-welcome").outline().small().label("Examples").on_click(
                                    move |_, _, cx| wb_welcome.update(cx, |_, cx| cx.emit(WorkbenchEvent::ShowWelcome)),
                                )),
                        ),
                )
                .into_any_element();
        };
        let title = loaded.name.clone();
        let dims = format!("{} rows · {} columns", loaded.preview.total_rows, loaded.columns.len());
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
