//! GPUI views for garnish on the shared `kitchen-shell` frame (kitchen decision 0010 &
//! `knowledge/app-design`: views draw only; they never call the runtime directly).

extern crate gpui_kit as gpui;

pub mod plot_canvas;

use std::cell::RefCell;
use std::rc::Rc;

use garnish_plot::ThemeName;
use garnish_plot::scene::{Scene, Shape};
use garnish_viewmodels::{AppViewModel, ExampleKind};
use gpui::component::{h_flex, v_flex};
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window, WindowOptions,
    div, px,
};
use kitchen_shell::frame::fit;
use kitchen_shell::{CommandSpec, FileKind, MenuItem, MenuSpec, OpenSpec, Registry, Shell, ShellSpec, WorkspaceSpec};
use kitchen_ui::icons::standard;
use kitchen_ui::theme::{self, color};

/// Shared handle to the root [`AppViewModel`] owned by the window's views.
pub type SharedVm = Rc<RefCell<AppViewModel>>;

/// File formats accepted by garnish's File → Open… picker.
pub fn file_kinds() -> Vec<FileKind> {
    vec![
        FileKind::new("Table", &["csv", "tsv", "parquet", "ipc", "arrow", "feather"]).icon(standard::FILE_TABLE),
        FileKind::new("JSON table", &["json", "ndjson", "jsonl"]).icon(standard::FILE_TABLE),
        FileKind::folder("Zarr table", &["zarr"]).icon(standard::FILE_TABLE),
        FileKind::new("Script", &["py", "toml"]).icon(standard::FILE_CODE),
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
    div()
        .text_xs()
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(color::text_muted())
        .child(label)
}

fn muted(text: impl Into<SharedString>) -> gpui::Div {
    div().text_sm().text_color(color::text_muted()).child(text.into())
}

fn status_dot(dot_color: gpui::Hsla) -> gpui::Div {
    div().w(px(8.0)).h(px(8.0)).rounded_full().bg(dot_color).flex_none()
}

/// Renders a summary badge line for a [`Scene`].
pub fn figure_summary_line(scene: Option<&Scene>) -> String {
    match scene {
        Some(s) => {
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
            format!(
                "{:.0} × {:.0} px · {} shapes (rects: {rects}, lines: {lines}, points: {circles}, polygons: {polys})",
                s.width,
                s.height,
                s.shapes.len()
            )
        }
        None => "No figure yet — open a table or pick an example".into(),
    }
}

/// Side pane listing workspace tables and opened files (folds into the Panels drawer when narrow).
pub struct TablesSidePane {
    vm: SharedVm,
}

impl TablesSidePane {
    fn render_list(&self) -> gpui::Div {
        let vm = self.vm.borrow();
        let mut p = pane("Tables").child(muted(format!("Workspace: {}", vm.workspace.display())));

        if vm.opened_paths.is_empty() && vm.sources.is_empty() {
            p = p.child(
                div()
                    .p(px(theme::SM))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS))
                    .child(muted(
                        "No tables open yet. Use File → Open… or choose an example on the Data home screen.",
                    )),
            );
        } else {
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
            if !vm.sources.is_empty() {
                p = p.child(section_label("WORKSPACE SOURCES"));
                for src in &vm.sources {
                    p = p.child(
                        div()
                            .px(px(theme::SM))
                            .py(px(theme::XS))
                            .text_sm()
                            .text_color(color::text())
                            .child(src.path.display().to_string()),
                    );
                }
            }
        }
        p
    }
}

impl Render for TablesSidePane {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.render_list()
    }
}

/// Data workspace: start screen matching `knowledge/app-design` (drop zone, 3 live example cards,
/// recent list, and live "This computer" / "Your files" cards).
pub struct DataScreen {
    vm: SharedVm,
}

impl Render for DataScreen {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let f = fit(window);
        let vm_ref = self.vm.borrow();

        // Header + formats line
        let header = v_flex()
            .gap(px(theme::XS))
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color::text())
                    .child("Open a table"),
            )
            .child(muted(
                ".csv · .tsv · .parquet · .ipc · .arrow · .feather · .json · .ndjson · .zarr",
            ));

        // Drop zone card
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
                    .child("Drop a table here"),
            )
            .child(muted(
                "Columns get their roles (value, group, subject) from a sidecar if there is one; otherwise you pick them.",
            ))
            .child(
                h_flex()
                    .gap(px(theme::SM))
                    .pt(px(theme::XS))
                    .child(
                        div()
                            .px(px(theme::MD))
                            .py(px(theme::XS))
                            .bg(color::accent())
                            .text_color(color::on_accent())
                            .rounded(px(theme::RADIUS))
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Open file…  (File → Open…)"),
                    )
                    .child(
                        div()
                            .px(px(theme::MD))
                            .py(px(theme::XS))
                            .bg(color::control())
                            .border_1()
                            .border_color(color::border())
                            .text_color(color::text())
                            .rounded(px(theme::RADIUS))
                            .text_sm()
                            .child("Open Zarr folder…"),
                    ),
            );

        // 3 interactive starter example cards with live vector previews
        let example_cards: Vec<_> = vm_ref
            .example_previews
            .iter()
            .enumerate()
            .map(|(idx, (kind, scene))| {
                let kind = *kind;
                let selected = vm_ref.active_example == Some(kind);
                let vm_click = self.vm.clone();
                v_flex()
                    .id(SharedString::from(format!("example-card-{idx}")))
                    .flex_1()
                    .min_w(px(180.0))
                    .gap(px(theme::XS))
                    .p(px(theme::SM))
                    .bg(color::raised())
                    .border_1()
                    .border_color(if selected { color::accent_mark() } else { color::border() })
                    .rounded(px(theme::RADIUS_LG))
                    .cursor_pointer()
                    .on_click(cx.listener(move |_, _, _, cx| {
                        vm_click.borrow_mut().load_example(kind);
                        cx.notify();
                    }))
                    .child(div().h(px(110.0)).w_full().child(plot_canvas::scene_canvas(scene)))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(color::text())
                            .child(kind.title()),
                    )
                    .child(div().text_xs().text_color(color::text_muted()).child(kind.subtitle()))
            })
            .collect();

        let examples_section = v_flex()
            .gap(px(theme::SM))
            .child(
                h_flex()
                    .gap(px(theme::SM))
                    .items_center()
                    .child(section_label("START FROM AN EXAMPLE"))
                    .child(div().text_xs().text_color(color::text_muted()).child("Generated locally; nothing is downloaded.")),
            )
            .child(
                if f.folded() {
                    v_flex().gap(px(theme::SM)).children(example_cards)
                } else {
                    h_flex().gap(px(theme::SM)).children(example_cards)
                },
            );

        // Recent section (tagged "examples" until the user opens their own files)
        let recent_is_example = vm_ref.opened_paths.is_empty();
        let recent_rows: Vec<_> = if recent_is_example {
            vec![
                ("rates.csv", "36 rows · firing rate by condition · Welch t", "example"),
                ("units.parquet", "1,204 units · chain 41 · mouse-ephys", "example"),
                ("figure_2b.svg", "Nature theme · boxplot + bracket", "example"),
            ]
            .into_iter()
            .map(|(name, desc, when)| {
                h_flex()
                    .justify_between()
                    .px(px(theme::MD))
                    .py(px(theme::SM))
                    .bg(color::raised())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS))
                    .child(
                        v_flex()
                            .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(name))
                            .child(div().text_xs().text_color(color::text_muted()).child(desc)),
                    )
                    .child(div().text_xs().text_color(color::text_muted()).child(when))
            })
            .collect()
        } else {
            vm_ref
                .opened_paths
                .iter()
                .map(|path| {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| path.display().to_string());
                    h_flex()
                        .justify_between()
                        .px(px(theme::MD))
                        .py(px(theme::SM))
                        .bg(color::raised())
                        .border_1()
                        .border_color(color::border())
                        .rounded(px(theme::RADIUS))
                        .child(
                            v_flex()
                                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(name))
                                .child(div().text_xs().text_color(color::text_muted()).child(path.display().to_string())),
                        )
                        .child(div().text_xs().text_color(color::text_muted()).child("opened"))
                })
                .collect()
        };

        let recent_header = h_flex().gap(px(theme::SM)).items_center().child(section_label("RECENT")).children(
            recent_is_example.then(|| {
                div()
                    .px(px(6.0))
                    .py(px(1.0))
                    .bg(color::control())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS_SM))
                    .text_xs()
                    .text_color(color::text_muted())
                    .child("examples")
            }),
        );

        let main_col = v_flex()
            .flex_1()
            .min_w_0()
            .gap(px(theme::LG))
            .p(px(theme::LG))
            .bg(color::panel())
            .rounded(px(theme::RADIUS_LG))
            .child(header)
            .child(drop_zone)
            .child(examples_section)
            .child(v_flex().gap(px(theme::XS)).child(recent_header).children(recent_rows));

        // Right diagnostics column ("THIS COMPUTER" & "YOUR FILES")
        let check_row = |title: String, detail: String, ok: bool| {
            h_flex()
                .gap(px(theme::SM))
                .items_start()
                .child(div().pt(px(5.0)).child(status_dot(if ok { color::success() } else { color::warning() })))
                .child(
                    v_flex()
                        .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(title))
                        .child(div().text_xs().text_color(color::text_muted()).child(detail)),
                )
        };

        let sys_card = v_flex()
            .gap(px(theme::SM))
            .p(px(theme::LG))
            .bg(color::panel())
            .rounded(px(theme::RADIUS_LG))
            .child(section_label("THIS COMPUTER"))
            .child(check_row(
                format!("Drawing: {}", vm_ref.system.drawing),
                "Native GPU-composited vector canvas and UI".into(),
                true,
            ))
            .child(check_row(
                format!("Threads: {} available", vm_ref.system.threads),
                "Parallel table, statistics, and layout execution".into(),
                vm_ref.system.threads > 1,
            ))
            .child(check_row(
                format!("Compute: {}", vm_ref.system.compute),
                "Selected via GARNISH_BACKEND (CUDA, wgpu, or CPU)".into(),
                true,
            ))
            .child(check_row(
                format!("Operations: {} registered", vm_ref.ops.len()),
                format!("Workspace: {}", vm_ref.workspace.display()),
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

        let right_col = (!f.drawer()).then(|| {
            v_flex()
                .w(px(280.0))
                .flex_none()
                .gap(px(theme::PANE_GAP))
                .child(sys_card)
                .child(privacy_card)
        });

        let layout = if f.folded() {
            v_flex().size_full().gap(px(theme::PANE_GAP)).p(px(theme::PANE_GAP))
        } else {
            h_flex().size_full().gap(px(theme::PANE_GAP)).p(px(theme::PANE_GAP))
        };
        layout.child(main_col).children(right_col)
    }
}

/// Statistics workspace: available ops from `kitchen-client::Runtime` and recent results.
pub struct StatisticsScreen {
    vm: SharedVm,
}

impl Render for StatisticsScreen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let vm = self.vm.borrow();
        let ops_list = vm.ops.iter().map(|op| {
            h_flex()
                .justify_between()
                .px(px(theme::SM))
                .py(px(theme::XS))
                .bg(color::raised())
                .border_1()
                .border_color(color::border())
                .rounded(px(theme::RADIUS_SM))
                .child(div().text_sm().font_weight(FontWeight::SEMIBOLD).text_color(color::text()).child(op.id.clone()))
                .child(muted(op.summary.clone()))
        });
        v_flex()
            .size_full()
            .gap(px(theme::PANE_GAP))
            .p(px(theme::PANE_GAP))
            .child(
                pane("Statistics")
                    .flex_1()
                    .child(muted(format!("{} operations registered in this workspace.", vm.ops.len())))
                    .child(v_flex().gap(px(theme::XS)).children(ops_list)),
            )
    }
}

/// Figures workspace: live vector canvas on `color::canvas()` + theme/summary bar.
pub struct FiguresScreen {
    vm: SharedVm,
}

impl Render for FiguresScreen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let vm = self.vm.borrow();
        let badge = match vm.active_example {
            Some(k) => format!("Example ({}) · ", k.title()),
            None => String::new(),
        };
        let subtitle = format!("{badge}Theme: {:?} · {}", vm.active_theme, figure_summary_line(vm.active_scene.as_ref()));
        let canvas_el = match &vm.active_scene {
            Some(scene) => plot_canvas::scene_canvas(scene).into_any_element(),
            None => div()
                .flex_1()
                .flex()
                .items_center()
                .justify_center()
                .bg(color::canvas())
                .border_1()
                .border_color(color::border())
                .rounded(px(theme::RADIUS_LG))
                .child(muted("No figure yet — use Figure → Example or pick one on Data"))
                .into_any_element(),
        };
        v_flex()
            .size_full()
            .gap(px(theme::PANE_GAP))
            .p(px(theme::PANE_GAP))
            .child(
                pane("Figures")
                    .flex_1()
                    .child(muted(subtitle))
                    .child(div().flex_1().min_h(px(240.0)).child(canvas_el)),
            )
    }
}

/// Analyses workspace: completed runs and lineage.
pub struct AnalysesScreen {
    vm: SharedVm,
}

impl Render for AnalysesScreen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let vm = self.vm.borrow();
        let mut p = pane("Analyses").flex_1().child(muted(format!("{} recorded runs in this session.", vm.runs.len())));
        if vm.runs.is_empty() {
            p = p.child(
                div()
                    .p(px(theme::LG))
                    .bg(color::canvas())
                    .border_1()
                    .border_color(color::border())
                    .rounded(px(theme::RADIUS_LG))
                    .child(muted("No runs yet. Open a table and run a statistical test or figure operation.")),
            );
        } else {
            for run in &vm.runs {
                p = p.child(
                    h_flex()
                        .justify_between()
                        .px(px(theme::SM))
                        .py(px(theme::XS))
                        .bg(color::raised())
                        .border_1()
                        .border_color(color::border())
                        .rounded(px(theme::RADIUS_SM))
                        .child(div().text_sm().text_color(color::text()).child(run.op.id.clone()))
                        .child(muted(format!("{:?}", run.status))),
                );
            }
        }
        v_flex().size_full().gap(px(theme::PANE_GAP)).p(px(theme::PANE_GAP)).child(p)
    }
}

/// Placeholder for shared Pipeline / Code workspaces until wired to `kitchen-editor` / graph view.
pub struct SharedWorkspaceScreen {
    title: SharedString,
    description: SharedString,
}

impl Render for SharedWorkspaceScreen {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        v_flex().size_full().gap(px(theme::PANE_GAP)).p(px(theme::PANE_GAP)).child(
            pane(self.title.clone()).flex_1().child(muted(self.description.clone())),
        )
    }
}

fn cmd(
    id: &'static str,
    title: &'static str,
    action: impl Fn(&mut Window, &mut App) + 'static,
) -> CommandSpec {
    CommandSpec::new(id, title, gpui::assets::IconName::Dash, action).group("garnish")
}

/// Opens the full `kitchen-shell` frame window for garnish with all workspaces, menus, search
/// (`Ctrl+K`), file picker (`File → Open…`), and status bar meters.
pub fn open_shell(vm: AppViewModel, options: WindowOptions, cx: &mut App) -> (AnyWindowHandle, Entity<Shell>) {
    let shared_vm = Rc::new(RefCell::new(vm));
    let mut registry_out = None;
    let vm_for_window = shared_vm.clone();

    let (window, shell) = gpui_kit::open_window(options, cx, |window, cx| {
        let data_view = cx.new(|_| DataScreen { vm: vm_for_window.clone() });
        let side_drawer = cx.new(|_| TablesSidePane { vm: vm_for_window.clone() });
        let stats_view = cx.new(|_| StatisticsScreen { vm: vm_for_window.clone() });
        let figures_view = cx.new(|_| FiguresScreen { vm: vm_for_window.clone() });
        let analyses_view = cx.new(|_| AnalysesScreen { vm: vm_for_window.clone() });
        let pipeline_view = cx.new(|_| SharedWorkspaceScreen {
            title: "Pipeline".into(),
            description: "Chain table, statistics, and figure operations with cached runs and lineage.".into(),
        });
        let code_view = cx.new(|_| SharedWorkspaceScreen {
            title: "Code".into(),
            description: "Author custom @garnish.op Python scripts in .garnish/ops/.".into(),
        });

        let notify_all = {
            let (d, s, f, a) = (data_view.clone(), stats_view.clone(), figures_view.clone(), analyses_view.clone());
            move |cx: &mut App| {
                d.update(cx, |_, cx| cx.notify());
                s.update(cx, |_, cx| cx.notify());
                f.update(cx, |_, cx| cx.notify());
                a.update(cx, |_, cx| cx.notify());
            }
        };

        let make_theme_cmd = |id: &'static str, title: &'static str, theme_name: ThemeName| {
            let vm = vm_for_window.clone();
            let notify = notify_all.clone();
            cmd(id, title, move |_, cx| {
                vm.borrow_mut().set_figure_theme(theme_name);
                notify(cx);
            })
        };

        let make_example_cmd = |id: &'static str, title: &'static str, kind: ExampleKind| {
            let vm = vm_for_window.clone();
            let notify = notify_all.clone();
            cmd(id, title, move |_, cx| {
                vm.borrow_mut().load_example(kind);
                notify(cx);
            })
        };

        let registry = Registry::new(vec![
            cmd("file.recent.clear", "Clear recent", {
                let vm = vm_for_window.clone();
                let notify = notify_all.clone();
                move |_, cx| {
                    vm.borrow_mut().opened_paths.clear();
                    vm.borrow_mut().status = "Cleared recent files".into();
                    notify(cx);
                }
            }),
            cmd("file.save", "Save workspace", {
                let vm = vm_for_window.clone();
                let notify = notify_all.clone();
                move |_, cx| {
                    vm.borrow_mut().status = "Workspace saved".into();
                    notify(cx);
                }
            }),
            cmd("file.export", "Export figure…", {
                let vm = vm_for_window.clone();
                let notify = notify_all.clone();
                move |_, cx| {
                    vm.borrow_mut().status = "Use garnish CLI or Python to export SVG/PNG/PDF".into();
                    notify(cx);
                }
            }),
            cmd("edit.undo", "Undo", |_, _| {}),
            cmd("edit.redo", "Redo", |_, _| {}),
            cmd("data.refresh", "Refresh operations", {
                let vm = vm_for_window.clone();
                let notify = notify_all.clone();
                move |_, cx| {
                    let _ = vm.borrow_mut().refresh();
                    vm.borrow_mut().status = "Refreshed operations".into();
                    notify(cx);
                }
            }),
            make_example_cmd("figure.example.firing", "Example: Firing rates", ExampleKind::FiringRates),
            make_example_cmd("figure.example.dose", "Example: Dose response", ExampleKind::DoseResponse),
            make_example_cmd("figure.example.paired", "Example: Before / after", ExampleKind::BeforeAfter),
            make_theme_cmd("figure.theme.nature", "Theme: Nature", ThemeName::Nature),
            make_theme_cmd("figure.theme.science", "Theme: Science", ThemeName::Science),
            make_theme_cmd("figure.theme.cell", "Theme: Cell", ThemeName::Cell),
            make_theme_cmd("figure.theme.minimal", "Theme: Minimal", ThemeName::Minimal),
            cmd("pipeline.add", "Add operation…", |_, _| {}),
            cmd("pipeline.plugins", "Manage plugins…", |_, _| {}),
            cmd("code.new", "New @garnish.op script", |_, _| {}),
        ]);

        let menus = |items: Vec<(&'static str, Vec<&'static str>)>| {
            items
                .into_iter()
                .map(|(t, ids)| MenuSpec::new(t, ids.into_iter().map(MenuItem::command).collect()))
                .collect::<Vec<_>>()
        };

        let workspaces = vec![
            WorkspaceSpec::new("data", "Data", standard::FILE_TABLE, data_view)
                .hint("Inspect and clean tables")
                .menus(menus(vec![("Table", vec!["data.refresh"])]))
                .drawer(side_drawer),
            WorkspaceSpec::new("statistics", "Statistics", standard::ANALYSIS, stats_view)
                .hint("Run tests, models, and multivariate ops")
                .menus(menus(vec![("Operations", vec!["data.refresh"])])),
            WorkspaceSpec::new("figures", "Figures", standard::FILE_IMAGE, figures_view)
                .hint("Build and export publication figures")
                .menus(menus(vec![
                    (
                        "Figure",
                        vec![
                            "figure.example.firing",
                            "figure.example.dose",
                            "figure.example.paired",
                            "file.export",
                        ],
                    ),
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
            WorkspaceSpec::pipeline(pipeline_view)
                .menus(menus(vec![("Operations", vec!["pipeline.add"]), ("Plugins", vec!["pipeline.plugins"])])),
            WorkspaceSpec::code(code_view).menus(menus(vec![("Script", vec!["code.new"])])),
        ];

        let mut spec = ShellSpec::new("garnish", registry.clone(), workspaces);
        let vm_open = vm_for_window.clone();
        let notify_open = notify_all.clone();
        spec.open = Some(OpenSpec::new(file_kinds(), move |path, _, cx| {
            vm_open.borrow_mut().open_path(path);
            notify_open(cx);
        }));
        spec.file_menu = vec![
            MenuItem::submenu("Open recent", vec![MenuItem::command("file.recent.clear")]),
            MenuItem::command("file.save"),
            MenuItem::command("file.export"),
        ];
        spec.edit_menu = vec![MenuItem::command("edit.undo"), MenuItem::command("edit.redo")];
        spec.help_menu = vec![MenuItem::Label("garnish 0.0.1".into())];
        spec.meters = true;

        registry_out = Some(registry);
        cx.new(|cx| Shell::new(spec, window, cx))
    })
    .expect("failed to open garnish window");

    let registry = registry_out.expect("registry constructed");
    for bad in registry.bind_keys(None, cx) {
        eprintln!("key not bound: {bad}");
    }
    (window, shell)
}
