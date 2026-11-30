//! GPUI views for garnish on the shared `kitchen-shell` frame, `kitchen-editor::CodeWorkspace`,
//! and `kitchen-shell::container` (kitchen decision 0010 & `knowledge/app-design`).

extern crate gpui_kit as gpui;

pub mod figures_view;
pub mod pipeline_host;
pub mod plot_canvas;

use garnish_plot::ThemeName;
use garnish_viewmodels::{AppViewModel, StatOp, TableGrid};
use gpui::component::button::{Button, ButtonVariants as _};
use gpui::component::{Selectable as _, Sizable as _, h_flex, v_flex};
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window, WindowOptions, div,
    px,
};
use kitchen_editor::{CodeEvent, CodeWorkspace};
use kitchen_shell::frame::fit;
use kitchen_shell::{CommandSpec, FileKind, MenuItem, MenuSpec, OpenSpec, Registry, Shell, ShellSpec, WorkspaceSpec};
use kitchen_ui::icons::standard;
use kitchen_ui::theme::{self, color};
use serde_json::json;

/// The window's state: the view-model every screen draws, as one GPUI entity. A change is an
/// update of it (`cx.notify()`): every screen observes it and redraws, and the frame hears its
/// events (a table opened: the welcome page closes). No screen reaches another.
pub struct Workbench {
    pub vm: AppViewModel,
    /// Work in progress off the UI thread (a table being read, a run).
    pub busy: bool,
}

/// What the frame does on the workbench's behalf.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkbenchEvent {
    /// A table opened (a file, a recent one, an example): the welcome page closes, Data shows it.
    TableOpened,
    /// Show the welcome page again (Help → Welcome, Data's empty state).
    ShowWelcome,
    /// Close the welcome page.
    DismissWelcome,
    /// Open the frame's file picker.
    OpenPicker,
    /// Show the Data workspace.
    ShowData,
}

impl gpui::EventEmitter<WorkbenchEvent> for Workbench {}

/// The handle every screen holds.
pub type SharedVm = Entity<Workbench>;

impl Workbench {
    /// Opens the table at `path` off the UI thread; Data shows it when it is read.
    pub fn open(wb: &SharedVm, path: std::path::PathBuf, cx: &mut App) {
        let job = wb.update(cx, |w, cx| {
            w.busy = true;
            cx.notify();
            w.vm.open_job(path)
        });
        let task = cx.background_spawn(async move { job.run() });
        let wb = wb.clone();
        cx.spawn(async move |cx| {
            let opened = task.await;
            let _ = wb.update(cx, |w, cx| {
                let ok = opened.is_ok();
                w.vm.take_open(opened);
                w.busy = false;
                if ok {
                    cx.emit(WorkbenchEvent::TableOpened);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Runs `ops` on the active table through the runtime, off the UI thread (`pipeline`: the
    /// Pipeline's steps, which get their headlines).
    pub fn run(wb: &SharedVm, ops: Vec<StatOp>, pipeline: bool, cx: &mut App) {
        let job = wb.update(cx, |w, cx| {
            let job = if pipeline { w.vm.pipeline_job() } else { w.vm.run_job(ops) };
            match job {
                Ok(j) => {
                    w.busy = true;
                    cx.notify();
                    Some(j)
                }
                Err(e) => {
                    w.vm.error = Some(e.clone());
                    w.vm.status = e;
                    cx.notify();
                    None
                }
            }
        });
        let Some(job) = job else { return };
        let task = cx.background_spawn(async move { job.run() });
        let wb = wb.clone();
        cx.spawn(async move |cx| {
            let outcome = task.await;
            let _ = wb.update(cx, |w, cx| {
                w.vm.take_runs(outcome, pipeline);
                w.busy = false;
                cx.notify();
            });
        })
        .detach();
    }
}

/// Binds workspace-scoped keys (including `kitchen-editor`'s `[code]` keybindings).
pub fn bind_keys(cx: &mut App) {
    kitchen_editor::keys::bind_keys(cx);
}

/// File formats accepted by garnish's File → Open… picker.
pub fn file_kinds() -> Vec<FileKind> {
    vec![
        FileKind::new("Table", &["csv", "tsv", "parquet", "ipc", "arrow", "feather", "json", "ndjson"])
            .icon(standard::FILE_TABLE),
        FileKind::folder("Zarr", &["zarr"]).icon(standard::FILE_TABLE),
        FileKind::new("Script", &["py"]).icon(standard::FILE_CODE),
    ]
}

fn pane(title: impl Into<SharedString>) -> gpui::Div {
    v_flex()
        .gap(px(theme::SM))
        .p(px(theme::LG))
        .bg(color::panel())
        .rounded(px(theme::RADIUS_LG))
        .child(div().text_base().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(title.into()))
}

fn section_label(label: &'static str) -> gpui::Div {
    div().text_xs().font_weight(FontWeight::SEMIBOLD).text_color(color::text_muted()).child(label)
}

fn muted(text: impl Into<SharedString>) -> gpui::Div {
    div().text_sm().text_color(color::text_muted()).child(text.into())
}

fn status_dot(dot_color: gpui::Hsla) -> gpui::Div {
    div().w(px(8.0)).h(px(8.0)).rounded_full().bg(dot_color).flex_none()
}

/// Renders a formatted [`TableGrid`] as a clean scrollable data table on `color::canvas()`.
fn render_table_grid(id: &'static str, grid: &TableGrid) -> impl IntoElement {
    let col_w = px(136.0);
    let header_row = h_flex().flex_none().bg(color::raised()).border_b_1().border_color(color::border()).children(
        grid.headers.iter().map(|h| {
            div()
                .w(col_w)
                .flex_none()
                .px(px(theme::SM))
                .py(px(6.0))
                .truncate()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(color::text())
                .child(h.clone())
        }),
    );

    let body_rows = grid.rows.iter().enumerate().map(|(idx, row)| {
        let row_bg = if idx % 2 == 1 { color::panel() } else { color::canvas() };
        h_flex().flex_none().bg(row_bg).border_b_1().border_color(color::grid()).children(row.iter().map(|cell| {
            div()
                .w(col_w)
                .flex_none()
                .px(px(theme::SM))
                .py(px(5.0))
                .truncate()
                .text_xs()
                .font_family(theme::fonts::MONO)
                .text_color(color::text())
                .child(cell.clone())
        }))
    });

    let footer = div()
        .flex_none()
        .px(px(theme::SM))
        .py(px(theme::XS))
        .bg(color::raised())
        .border_t_1()
        .border_color(color::border())
        .text_xs()
        .text_color(color::text_muted())
        .child(format!("Showing {} of {} rows · {} columns", grid.rows.len(), grid.total_rows, grid.headers.len()));

    v_flex()
        .flex_1()
        .min_h(px(160.0))
        .bg(color::canvas())
        .border_1()
        .border_color(color::border())
        .rounded(px(theme::RADIUS_LG))
        .overflow_hidden()
        .child(header_row)
        .child(
            div()
                .flex_1()
                .min_h_0()
                .overflow_hidden()
                .child(div().id(id).size_full().overflow_y_scroll().child(v_flex().children(body_rows))),
        )
        .child(footer)
}

/// Side pane listing workspace tables and opened files (folds into the Panels drawer when narrow).
pub struct TablesSidePane {
    vm: SharedVm,
}

impl TablesSidePane {
    pub fn new(vm: SharedVm, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |_, _, cx| cx.notify()).detach();
        Self { vm }
    }

    fn render_list(&self, cx: &Context<Self>) -> gpui::Div {
        let vm = &self.vm.read(cx).vm;
        let mut p = pane("Tables").child(
            div()
                .text_xs()
                .text_color(color::text_muted())
                .truncate()
                .child(format!("Workspace: {}", vm.workspace.display())),
        );

        if let Some(active) = &vm.active_table {
            p = p.child(section_label("ACTIVE TABLE")).child(
                div()
                    .px(px(theme::SM))
                    .py(px(theme::XS))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::accent_mark())
                    .rounded(px(theme::RADIUS_SM))
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color::text())
                    .child(active.name.clone()),
            );
        }

        if !vm.opened_paths.is_empty() {
            p = p.child(section_label("OPENED FILES"));
            for path in &vm.opened_paths {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| path.display().to_string());
                p = p.child(
                    div()
                        .px(px(theme::SM))
                        .py(px(theme::XS))
                        .bg(color::raised())
                        .border_1()
                        .border_color(color::border())
                        .rounded(px(theme::RADIUS_SM))
                        .text_sm()
                        .text_color(color::text())
                        .child(name),
                );
            }
        }
        p
    }
}

impl Render for TablesSidePane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_list(cx)
    }
}

/// VS Code-style Welcome overlay (shown on launch without taking a tab in the title-bar switcher;
/// reopened anytime from `Help → Welcome` or `Ctrl+K`).
pub struct WelcomeOverlay {
    vm: SharedVm,
}

impl WelcomeOverlay {
    pub fn new(vm: SharedVm, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |_, _, cx| cx.notify()).detach();
        Self { vm }
    }
}

impl Render for WelcomeOverlay {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fit(window);
        let vm_ref = &self.vm.read(cx).vm;

        let header = h_flex()
            .justify_between()
            .items_start()
            .child(
                v_flex()
                    .gap(px(theme::XS))
                    .child(
                        div()
                            .text_xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::text())
                            .child("Welcome to garnish"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_family(theme::fonts::MONO)
                            .text_color(color::text_muted())
                            .child(".csv · .tsv · .parquet · .ipc · .arrow · .feather · .json · .ndjson · .zarr"),
                    ),
            )
            .child(Button::new("welcome-close").ghost().xsmall().label("× Close").on_click({
                let wb = self.vm.clone();
                move |_, _, cx| wb.update(cx, |_, cx| cx.emit(WorkbenchEvent::DismissWelcome))
            }));

        let wb_open = self.vm.clone();
        let drop_zone = v_flex()
            .gap(px(theme::SM))
            .p(px(theme::LG))
            .bg(color::raised())
            .border_1()
            .border_color(color::border())
            .rounded(px(theme::RADIUS_LG))
            .child(
                div()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color::text())
                    .child("Open a table"),
            )
            .child(muted(
                "Columns get their roles (measure, group, id) from a .columns.json sidecar if present; otherwise adjust them in Data.",
            ))
            .child(
                h_flex()
                    .gap(px(theme::SM))
                    .pt(px(theme::XS))
                    .child(
                        Button::new("welcome-open-file")
                            .primary()
                            .xsmall()
                            .label("Open file…")
                            .on_click(move |_, _, cx| wb_open.update(cx, |_, cx| cx.emit(WorkbenchEvent::OpenPicker))),
                    ),
            )
            .children(vm_ref.error.clone().map(|err| {
                div()
                    .px(px(theme::SM))
                    .py(px(theme::XS))
                    .bg(color::control())
                    .border_1()
                    .border_color(color::danger())
                    .rounded(px(theme::RADIUS_SM))
                    .text_xs()
                    .text_color(color::danger())
                    .child(err)
            }));

        let example_cards: Vec<_> = vm_ref
            .example_previews
            .iter()
            .enumerate()
            .map(|(idx, (kind, scene))| {
                let kind = *kind;
                let vm_click = self.vm.clone();
                v_flex()
                    .id(SharedString::from(format!("welcome-dataset-{idx}")))
                    .flex_1()
                    .min_w(px(170.0))
                    .gap(px(theme::XS))
                    .p(px(theme::SM))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::border())
                    .hover(|d| d.border_color(color::accent_mark()))
                    .rounded(px(theme::RADIUS_LG))
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _window, cx| {
                        vm_click.update(cx, |w, cx| {
                            w.vm.load_example(kind);
                            cx.emit(WorkbenchEvent::TableOpened);
                            cx.notify();
                        });
                    }))
                    .child(div().h(px(96.0)).w_full().child(plot_canvas::mini_canvas(scene)))
                    .child(
                        div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(kind.title()),
                    )
                    .child(div().text_xs().text_color(color::text_muted()).child(kind.subtitle()))
            })
            .collect();

        let examples_section = v_flex()
            .gap(px(theme::SM))
            .child(
                h_flex().gap(px(theme::SM)).items_center().child(section_label("BENCHMARK DATASETS")).child(
                    div()
                        .text_xs()
                        .text_color(color::text_muted())
                        .child("Classic scientific datasets bundled locally; click to open in Data."),
                ),
            )
            .child(if f.folded() {
                v_flex().gap(px(theme::SM)).children(example_cards)
            } else {
                h_flex().gap(px(theme::SM)).children(example_cards)
            });

        let recent_body: Vec<gpui::AnyElement> = if vm_ref.opened_paths.is_empty() {
            vec![
                div()
                    .px(px(theme::MD))
                    .py(px(theme::SM))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS))
                    .text_xs()
                    .text_color(color::text_muted())
                    .child("No recent files yet. Click Open file… or choose a benchmark dataset above.")
                    .into_any_element(),
            ]
        } else {
            vm_ref
                .opened_paths
                .iter()
                .enumerate()
                .map(|(i, path)| {
                    let path_clone = path.clone();
                    let vm_open = self.vm.clone();
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    h_flex()
                        .id(SharedString::from(format!("recent-path-{i}")))
                        .justify_between()
                        .gap(px(theme::SM))
                        .px(px(theme::MD))
                        .py(px(theme::SM))
                        .bg(color::raised())
                        .border_1()
                        .border_color(color::border())
                        .hover(|d| d.border_color(color::accent_mark()))
                        .rounded(px(theme::RADIUS))
                        .cursor_pointer()
                        .on_click(cx.listener(move |_, _, _window, cx| {
                            Workbench::open(&vm_open, path_clone.clone(), cx);
                        }))
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(color::text())
                                        .truncate()
                                        .child(name),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(color::text_muted())
                                        .truncate()
                                        .child(path.display().to_string()),
                                ),
                        )
                        .child(div().flex_none().text_xs().text_color(color::text_muted()).child("open"))
                        .into_any_element()
                })
                .collect()
        };

        let main_col = div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .bg(color::panel())
            .rounded(px(theme::RADIUS_LG))
            .overflow_hidden()
            .child(
                v_flex()
                    .id("welcome-main-col")
                    .size_full()
                    .gap(px(theme::LG))
                    .p(px(theme::LG))
                    .overflow_y_scroll()
                    .child(header)
                    .child(drop_zone)
                    .child(examples_section)
                    .child(v_flex().gap(px(theme::XS)).child(section_label("RECENT")).children(recent_body)),
            );

        let check_row = |title: String, detail: String, ok: bool| {
            h_flex()
                .gap(px(theme::SM))
                .items_start()
                .w_full()
                .child(div().pt(px(5.0)).flex_none().child(status_dot(if ok {
                    color::success()
                } else {
                    color::warning()
                })))
                .child(
                    v_flex()
                        .flex_1()
                        .min_w_0()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(title))
                        .child(div().text_xs().text_color(color::text_muted()).child(detail)),
                )
        };

        let ws_short = vm_ref
            .workspace
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| vm_ref.workspace.display().to_string());

        let sys_card = v_flex()
            .gap(px(theme::SM))
            .p(px(theme::LG))
            .bg(color::panel())
            .rounded(px(theme::RADIUS_LG))
            .child(section_label("THIS COMPUTER"))
            .child(check_row(
                format!("Drawing: {}", vm_ref.system.drawing),
                "GPU-composited vector canvas and UI".into(),
                true,
            ))
            .child(check_row(
                format!("Threads: {} available", vm_ref.system.threads),
                "Parallel table, statistics, and layout".into(),
                vm_ref.system.threads > 1,
            ))
            .child(check_row(
                format!("Compute: {}", vm_ref.system.compute),
                "Selected via GARNISH_BACKEND (CUDA, wgpu, or CPU)".into(),
                true,
            ))
            .child(check_row(
                format!("Operations: {} registered", vm_ref.ops.len()),
                format!("Workspace: {ws_short}"),
                !vm_ref.ops.is_empty(),
            ));

        let privacy_card = v_flex()
            .gap(px(theme::XS))
            .p(px(theme::LG))
            .bg(color::panel())
            .rounded(px(theme::RADIUS_LG))
            .child(section_label("YOUR FILES"))
            .child(muted(
                "Opened files stay on this computer. Only the parts on screen are read; nothing is uploaded unless you connect to a server.",
            ));

        let right_col = (!f.drawer())
            .then(|| v_flex().w(px(300.0)).flex_none().gap(px(theme::PANE_GAP)).child(sys_card).child(privacy_card));

        let layout = if f.folded() {
            v_flex().size_full().gap(px(theme::PANE_GAP)).p(px(theme::PANE_GAP))
        } else {
            h_flex().size_full().gap(px(theme::PANE_GAP)).p(px(theme::PANE_GAP))
        };
        div().size_full().bg(color::chrome()).child(layout.child(main_col).children(right_col))
    }
}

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
        // A role tag clicked: the next role, kept on the table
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

    /// Builds the table view's columns off the UI thread when another table opened; the role
    /// tags follow the table's roles.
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

/// Statistics workspace: select value/group columns from the open table, run real `garnish-ops`
/// tests, and inspect the resulting statistics table immediately.
pub struct StatisticsScreen {
    vm: SharedVm,
}

impl StatisticsScreen {
    pub fn new(vm: SharedVm, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |_, _, cx| cx.notify()).detach();
        Self { vm }
    }
}

impl Render for StatisticsScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vm_ref = &self.vm.read(cx).vm;
        let Some(loaded) = &vm_ref.active_table else {
            return v_flex()
                .size_full()
                .p(px(theme::PANE_GAP))
                .child(
                    pane("Statistics")
                        .flex_1()
                        .child(muted("No table open yet. Open a table via File → Open… or Help → Welcome first.")),
                )
                .into_any_element();
        };

        let table_label = format!("Active table: {} ({} rows)", loaded.name, loaded.preview.total_rows);

        let val_buttons = loaded.columns.iter().filter(|c| c.is_numeric).enumerate().map(|(i, c)| {
            let selected = vm_ref.selected_value_col.as_deref() == Some(c.name.as_str());
            let col_name = c.name.clone();
            let vm_c = self.vm.clone();
            let b = Button::new(SharedString::from(format!("stat-val-{i}"))).xsmall().label(c.name.clone()).on_click(
                move |_, _, cx| {
                    vm_c.update(cx, |w, cx| {
                        w.vm.set_value_col(col_name.clone());
                        cx.notify();
                    });
                },
            );
            if selected { b.primary() } else { b.outline() }
        });

        let grp_buttons = loaded.columns.iter().enumerate().map(|(i, c)| {
            let selected = vm_ref.selected_group_col.as_deref() == Some(c.name.as_str());
            let col_name = c.name.clone();
            let vm_c = self.vm.clone();
            let b = Button::new(SharedString::from(format!("stat-grp-{i}"))).xsmall().label(c.name.clone()).on_click(
                move |_, _, cx| {
                    vm_c.update(cx, |w, cx| {
                        w.vm.set_group_col(col_name.clone());
                        cx.notify();
                    });
                },
            );
            if selected { b.primary() } else { b.outline() }
        });

        let op_buttons = StatOp::ALL.into_iter().enumerate().map(|(i, op)| {
            let vm_c = self.vm.clone();
            Button::new(SharedString::from(format!("stat-run-{i}"))).outline().xsmall().label(op.label()).on_click(
                move |_, _, cx| {
                    Workbench::run(&vm_c, vec![op], false, cx);
                },
            )
        });

        let latest_result = if let Some(entry) = vm_ref.analyses.first() {
            let mut box_el = v_flex().flex_1().min_h_0().gap(px(theme::SM)).child(
                h_flex()
                    .justify_between()
                    .items_baseline()
                    .child(
                        div()
                            .text_base()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::text())
                            .child(entry.title.clone()),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_family(theme::fonts::MONO)
                            .text_color(color::accent_mark())
                            .child(entry.headline.clone()),
                    ),
            );
            if let Some(grid) = &entry.grid {
                box_el = box_el.child(render_table_grid("stat-result-scroll", grid));
            }
            box_el.into_any_element()
        } else {
            div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .bg(color::canvas())
                .border_1()
                .border_color(color::border())
                .rounded(px(theme::RADIUS_LG))
                .child(muted("Pick a value column, grouping column, and click a statistical test above."))
                .into_any_element()
        };

        v_flex()
            .size_full()
            .gap(px(theme::PANE_GAP))
            .p(px(theme::PANE_GAP))
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .gap(px(theme::MD))
                    .p(px(theme::LG))
                    .bg(color::panel())
                    .rounded(px(theme::RADIUS_LG))
                    .child(
                        h_flex()
                            .justify_between()
                            .items_baseline()
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(color::text())
                                    .child("Statistics"),
                            )
                            .child(muted(table_label)),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap(px(theme::SM))
                            .items_center()
                            .child(section_label("VALUE"))
                            .children(val_buttons)
                            .child(div().w(px(theme::MD)))
                            .child(section_label("GROUP"))
                            .children(grp_buttons),
                    )
                    .child(
                        h_flex()
                            .flex_wrap()
                            .gap(px(theme::XS))
                            .items_center()
                            .child(section_label("RUN TEST"))
                            .children(op_buttons),
                    )
                    .children(vm_ref.error.clone().map(|err| {
                        div()
                            .px(px(theme::SM))
                            .py(px(theme::XS))
                            .bg(color::control())
                            .border_1()
                            .border_color(color::danger())
                            .rounded(px(theme::RADIUS_SM))
                            .text_xs()
                            .text_color(color::danger())
                            .child(err)
                    }))
                    .child(latest_result),
            )
            .into_any_element()
    }
}

/// Analyses workspace: full session log of every completed statistical analysis and run.
pub struct AnalysesScreen {
    vm: SharedVm,
}

impl AnalysesScreen {
    pub fn new(vm: SharedVm, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |_, _, cx| cx.notify()).detach();
        Self { vm }
    }
}

impl Render for AnalysesScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vm = &self.vm.read(cx).vm;
        let mut content = v_flex().id("analyses-scroll").size_full().gap(px(theme::MD)).overflow_y_scroll();

        if vm.analyses.is_empty() {
            content = content.child(
                div()
                    .p(px(theme::LG))
                    .bg(color::canvas())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS_LG))
                    .child(muted("No analyses recorded yet. Open a table and run a test in Statistics or Pipeline.")),
            );
        } else {
            for entry in &vm.analyses {
                content = content.child(
                    v_flex()
                        .gap(px(theme::XS))
                        .p(px(theme::MD))
                        .bg(color::raised())
                        .border_1()
                        .border_color(color::border())
                        .rounded(px(theme::RADIUS))
                        .child(
                            h_flex()
                                .justify_between()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(color::text())
                                        .child(entry.title.clone()),
                                )
                                .child(div().text_xs().text_color(color::text_muted()).child(entry.table_name.clone())),
                        )
                        .child(
                            div()
                                .text_sm()
                                .font_family(theme::fonts::MONO)
                                .text_color(color::accent_mark())
                                .child(entry.headline.clone()),
                        ),
                );
            }
        }

        v_flex().size_full().gap(px(theme::PANE_GAP)).p(px(theme::PANE_GAP)).child(
            pane("Analyses")
                .flex_1()
                .min_h_0()
                .child(muted(format!("{} recorded analyses in this session.", vm.analyses.len())))
                .child(div().flex_1().min_h_0().overflow_hidden().child(content)),
        )
    }
}

fn cmd(id: &'static str, title: &'static str, action: impl Fn(&mut Window, &mut App) + 'static) -> CommandSpec {
    CommandSpec::new(id, title, gpui::assets::IconName::Dash, action).group("garnish")
}

/// Opens the full `kitchen-shell` frame window for garnish with `Data`, `Statistics`, `Figures`,
/// `Analyses`, `Pipeline`, and `kitchen_editor::CodeWorkspace`, plus Welcome as a dismissible
/// `Shell` overlay (no Welcome tab in the switcher).
pub fn open_shell(vm: AppViewModel, options: WindowOptions, cx: &mut App) -> (AnyWindowHandle, Entity<Shell>) {
    let show_welcome_on_start = vm.active_table.is_none();
    let wb: SharedVm = cx.new(|_| Workbench { vm, busy: false });
    let mut registry_out = None;

    let (window, shell) = gpui_kit::open_window(options, cx, |window, cx| {
        let welcome_view = cx.new(|cx| WelcomeOverlay::new(wb.clone(), cx));
        let data_view = cx.new(|cx| DataScreen::new(wb.clone(), cx));
        let side_drawer = cx.new(|cx| TablesSidePane::new(wb.clone(), cx));
        let stats_view = cx.new(|cx| StatisticsScreen::new(wb.clone(), cx));
        let figures_view = cx.new(|cx| figures_view::FiguresScreen::new(wb.clone(), window, cx));
        let analyses_view = cx.new(|cx| AnalysesScreen::new(wb.clone(), cx));
        // kitchen's Pipeline workspace, garnish's operations and table in it
        let pipeline_host: std::rc::Rc<dyn kitchen_pipeline::PipelineHost> =
            std::rc::Rc::new(pipeline_host::GarnishPipeline::new(wb.clone()));
        let first_pipeline = pipeline_host::GarnishPipeline::starting_pipeline(&wb, cx);
        let pipeline_view =
            cx.new(|cx| kitchen_pipeline::PipelineWorkspace::new(pipeline_host, first_pipeline, window, cx));

        // Shared Code workspace from `kitchen-editor`: the workspace's script ops
        let ops_dir = wb.read(cx).vm.ops_dir();
        let _ = std::fs::create_dir_all(&ops_dir);
        let types = ["table", "figure", "stats", "model", "clusters"].into_iter().map(String::from).collect();
        let wb_ctx = wb.clone();
        let code_view = cx.new(|cx| {
            CodeWorkspace::new(
                ops_dir,
                types,
                move |cx| {
                    let vm = &wb_ctx.read(cx).vm;
                    json!({
                        "workspace": vm.workspace.display().to_string(),
                        "table": vm.active_table.as_ref().map(|t| t.name.clone()),
                        "value_col": vm.selected_value_col,
                        "group_col": vm.selected_group_col,
                    })
                },
                window,
                cx,
            )
        });

        // A command changes the workbench; every screen observing it redraws
        let change = |id: &'static str, title: &'static str, f: fn(&mut AppViewModel)| {
            let wb = wb.clone();
            cmd(id, title, move |_, cx| {
                wb.update(cx, |w, cx| {
                    f(&mut w.vm);
                    cx.notify();
                })
            })
        };
        let run_cmd = |id: &'static str, title: &'static str, op: StatOp| {
            let wb = wb.clone();
            cmd(id, title, move |_, cx| Workbench::run(&wb, vec![op], false, cx))
        };
        let event = |id: &'static str, title: &'static str, e: WorkbenchEvent| {
            let wb = wb.clone();
            cmd(id, title, move |_, cx| wb.update(cx, |_, cx| cx.emit(e)))
        };

        let registry = Registry::new(vec![
            event("help.welcome", "Welcome page", WorkbenchEvent::ShowWelcome),
            change("file.recent.clear", "Clear recent", |vm| vm.opened_paths.clear()),
            change("file.close", "Close table", |vm| vm.close_table()),
            {
                let wb = wb.clone();
                cmd("file.export", "Export figure as SVG…", move |_, cx| export_svg(&wb, cx))
            },
            cmd("edit.undo", "Undo", |_, _| {}),
            cmd("edit.redo", "Redo", |_, _| {}),
            change("data.refresh", "Refresh operations", |vm| {
                let _ = vm.refresh();
            }),
            run_cmd("stats.describe", "Describe", StatOp::Describe),
            run_cmd("stats.welch", "Pairwise Welch t-test", StatOp::PairwiseWelch),
            run_cmd("stats.anova", "One-way ANOVA", StatOp::OneWayAnova),
            run_cmd("stats.kruskal", "Kruskal–Wallis", StatOp::KruskalWallis),
            run_cmd("stats.shapiro", "Shapiro–Wilk normality", StatOp::ShapiroWilk),
            run_cmd("stats.tukey", "Tukey HSD", StatOp::TukeyHsd),
            change("figure.generate", "Generate figure", |vm| vm.add_generated_figure()),
            change("figure.theme.nature", "Theme: Nature", |vm| vm.set_figure_theme(ThemeName::Nature)),
            change("figure.theme.science", "Theme: Science", |vm| vm.set_figure_theme(ThemeName::Science)),
            change("figure.theme.cell", "Theme: Cell", |vm| vm.set_figure_theme(ThemeName::Cell)),
            change("figure.theme.minimal", "Theme: Minimal", |vm| vm.set_figure_theme(ThemeName::Minimal)),
        ]);

        // Register `kitchen-editor` scripts into the shared command registry
        {
            let r = registry.clone();
            let weak = code_view.downgrade();
            code_view.update(cx, |w, _| w.register(&r, weak));
            let r_sub = registry.clone();
            cx.subscribe(&code_view, move |ws, ev: &CodeEvent, cx| {
                if matches!(ev, CodeEvent::ScriptsChanged) {
                    let weak = ws.downgrade();
                    ws.update(cx, |w, _| w.register(&r_sub, weak));
                }
            })
            .detach();
        }

        let menus = |items: Vec<(&'static str, Vec<&'static str>)>| {
            items
                .into_iter()
                .map(|(t, ids)| MenuSpec::new(t, ids.into_iter().map(MenuItem::command).collect()))
                .collect::<Vec<_>>()
        };

        let workspaces = vec![
            WorkspaceSpec::new("data", "Data", standard::FILE_TABLE, data_view)
                .hint("Inspect tables & column roles")
                .menus(menus(vec![("Table", vec!["file.close", "data.refresh"])]))
                .drawer(side_drawer),
            WorkspaceSpec::new("statistics", "Statistics", standard::ANALYSIS, stats_view)
                .hint("Run tests and models")
                .menus(menus(vec![(
                    "Test",
                    vec![
                        "stats.describe",
                        "stats.welch",
                        "stats.anova",
                        "stats.kruskal",
                        "stats.shapiro",
                        "stats.tukey",
                    ],
                )])),
            WorkspaceSpec::new("figures", "Figures", standard::FILE_IMAGE, figures_view)
                .hint("Gallery & figure container")
                .menus(menus(vec![
                    ("Figure", vec!["figure.generate", "file.export"]),
                    (
                        "Theme",
                        vec![
                            "figure.theme.nature",
                            "figure.theme.science",
                            "figure.theme.cell",
                            "figure.theme.minimal",
                        ],
                    ),
                ])),
            WorkspaceSpec::new("analyses", "Analyses", standard::CURATION, analyses_view)
                .hint("Runs, lineage, and saved results"),
            WorkspaceSpec::pipeline(pipeline_view.clone()).menus(kitchen_pipeline::PipelineWorkspace::menu_specs()),
            WorkspaceSpec::code(code_view),
        ];

        let mut spec = ShellSpec::new("garnish", registry.clone(), workspaces);
        let wb_open = wb.clone();
        spec.open = Some(OpenSpec::new(file_kinds(), move |path, _, cx| Workbench::open(&wb_open, path, cx)));
        spec.file_menu = vec![
            MenuItem::submenu("Open recent", vec![MenuItem::command("file.recent.clear")]),
            MenuItem::command("file.close"),
            MenuItem::command("file.export"),
        ];
        spec.edit_menu = vec![MenuItem::command("edit.undo"), MenuItem::command("edit.redo")];
        spec.help_menu = vec![
            MenuItem::command("help.welcome"),
            MenuItem::Label(format!("garnish {}", env!("CARGO_PKG_VERSION")).into()),
        ];
        spec.meters = true;

        kitchen_pipeline::PipelineWorkspace::register(pipeline_view.downgrade(), &registry);
        // A table opened: the pipeline's operations and its source follow
        {
            let doc = pipeline_view.read(cx).doc().clone();
            cx.subscribe(&wb, move |_, e: &WorkbenchEvent, cx| {
                if *e == WorkbenchEvent::TableOpened {
                    doc.update(cx, |d, cx| {
                        d.refresh_catalog(cx);
                        if d.pipeline().sources.is_empty() {
                            d.edit(cx, |g, _| {
                                g.pipeline.sources.insert("table".into(), kitchen_contract::Type::new("table"));
                                Ok(())
                            });
                        }
                    });
                }
            })
            .detach();
        }
        registry_out = Some(registry);
        let shell_entity = cx.new(|cx| Shell::new(spec, window, cx));

        // The frame acts on the workbench's events: the welcome page, the file picker
        let (shell_w, welcome_w) = (shell_entity.downgrade(), welcome_view.clone());
        window
            .subscribe(&wb, cx, move |_, e: &WorkbenchEvent, window, cx| {
                let e = *e;
                let welcome = welcome_w.clone();
                let _ = shell_w.update(cx, |s, cx| match e {
                    WorkbenchEvent::TableOpened => {
                        s.set_overlay(None, window, cx);
                        s.set_workspace("data", cx);
                    }
                    WorkbenchEvent::DismissWelcome => s.set_overlay(None, window, cx),
                    WorkbenchEvent::ShowWelcome => s.set_overlay(Some(welcome.into()), window, cx),
                    WorkbenchEvent::OpenPicker => s.open_picker(window, cx),
                    WorkbenchEvent::ShowData => {
                        s.set_overlay(None, window, cx);
                        s.set_workspace("data", cx);
                    }
                });
            })
            .detach();

        if show_welcome_on_start {
            shell_entity.update(cx, |s, cx| s.set_overlay(Some(welcome_view.into()), window, cx));
        }
        shell_entity
    })
    .expect("failed to open garnish window");

    let registry = registry_out.expect("registry constructed");
    for bad in registry.bind_keys(None, cx) {
        eprintln!("key not bound: {bad}");
    }
    (window, shell)
}

/// File → Export figure as SVG…: where, chosen in a save dialog (the workspace by default).
pub(crate) fn export_svg(wb: &SharedVm, cx: &mut App) {
    let dir = wb.read(cx).vm.workspace.clone();
    let rx = cx.prompt_for_new_path(&dir, Some("figure.svg"));
    let wb = wb.clone();
    cx.spawn(async move |cx| {
        if let Ok(Ok(Some(path))) = rx.await {
            let _ = wb.update(cx, |w, cx| {
                if let Err(e) = w.vm.export_active_svg(&path) {
                    w.vm.error = Some(e);
                }
                cx.notify();
            });
        }
    })
    .detach();
}
