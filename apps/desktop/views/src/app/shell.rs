//! Window frame wiring: `kitchen-shell` workspaces, command registry, menus, and keybindings.

use garnish_app_api::commands;
use garnish_app_viewmodels::{AppViewModel, StatOp};
use gpui::{AnyWindowHandle, App, AppContext as _, Entity, Task, Window, WindowOptions};
use kitchen_editor::{CodeEvent, CodeWorkspace};
use kitchen_shell::{CommandSpec, FileKind, MenuItem, MenuSpec, OpenSpec, Registry, Shell, ShellSpec, WorkspaceSpec};
use kitchen_ui::icons::standard;
use lienzo::ThemeName;
use serde_json::json;

use crate::app::workbench::{export_figure, open_session, save_session, save_table};
use crate::screens::{AnalysesScreen, HomeScreen, TablesSidePane};
use crate::screens::{explore, figures, palette, pipeline, settings, statistics};
use crate::{SharedVm, Workbench, WorkbenchEvent};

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

/// The user's Python tools choices: `<config>/garnish/python-tools.json`.
#[cfg(not(target_family = "wasm"))]
fn python_tools_path() -> Option<std::path::PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("APPDATA").map(std::path::PathBuf::from))
        .or_else(|| std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(".config")))
        .map(|c| c.join("garnish").join("python-tools.json"))
}

fn cmd(id: &'static str, title: &'static str, action: impl Fn(&mut Window, &mut App) + 'static) -> CommandSpec {
    CommandSpec::new(id, title, gpui::assets::IconName::Dash, action).group("garnish")
}

/// Opens the full `kitchen-shell` frame window for garnish with `Explore`, `Statistics`, `Figures`,
/// `Analyses`, `Pipeline`, and `kitchen_editor::CodeWorkspace`, plus the start screen (kitchen-shell's Home) as a dismissible
/// `Shell` overlay. The window opens on a later turn of the event loop: the task gives its handle
/// and the shell once it is open (the app detaches it; a test runs the executor, then
/// `kitchen_ui::window::ready`).
pub fn open_shell(
    vm: AppViewModel,
    options: WindowOptions,
    cx: &mut App,
) -> Task<gpui::Result<(AnyWindowHandle, Entity<Shell>)>> {
    let show_home_on_start = vm.active_table.is_none();
    // The project's Python environment (its venv, else the one for every project) for Code, the
    // Console and the table-code view
    kitchen_shell::python_env::set_project(Some(vm.workspace.clone()));
    let wb: SharedVm = cx.new(|_| Workbench { vm, busy: false, open_script: None });
    Workbench::watch_raw(&wb, cx);
    Workbench::watch_calls(&wb, cx);
    kitchen_ui::window::open(
        options,
        cx,
        move |window, cx| {
            let home_view = cx.new(|cx| HomeScreen::new(wb.clone(), cx));
            let palette_modal = cx.new(|cx| palette::PaletteCreatorModal::new(wb.clone(), window, cx));
            let side_drawer = cx.new(|cx| TablesSidePane::new(wb.clone(), cx));
            let stats_view = cx.new(|cx| statistics::StatisticsWorkspace::new(wb.clone(), window, cx));
            let figures_view = cx.new(|cx| figures::FiguresScreen::new(wb.clone(), window, cx));
            let analyses_view = cx.new(|cx| AnalysesScreen::new(wb.clone(), cx));

            let pipeline_host: std::rc::Rc<dyn kitchen_pipeline::PipelineHost> =
                std::rc::Rc::new(pipeline::host::GarnishPipeline::new(wb.clone()));
            let first_pipeline = pipeline::host::GarnishPipeline::starting_pipeline(&wb, cx);
            let pipeline_view =
                cx.new(|cx| kitchen_pipeline::PipelineWorkspace::new(pipeline_host, first_pipeline, window, cx));

            let ops_dir = wb.read(cx).vm.ops_dir();
            let _ = std::fs::create_dir_all(&ops_dir);
            let options = garnish_app_viewmodels::script_options();
            let types = options.types.iter().map(|t| t.as_str().to_string()).collect();
            let wb_ctx = wb.clone();
            let code_view = cx.new(|cx| {
                CodeWorkspace::with_store(
                    ops_dir,
                    std::rc::Rc::new(kitchen_editor::FileStore),
                    Some(options),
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
            // One Console, in Explore and in Code
            let console = crate::screens::code::console(&wb, window, cx);
            code_view.update(cx, |w, _| w.set_console(console.clone()));
            let code_w = code_view.downgrade();
            let explore_view = cx.new(|cx| explore::ExploreWorkspace::new(wb.clone(), console, window, cx));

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
                event(commands::WELCOME, "Start screen", WorkbenchEvent::ShowHome),
                change(commands::RECENT_CLEAR, "Clear recent", |vm| vm.opened_paths.clear()),
                change(commands::FILE_CLOSE, "Close table", |vm| vm.close_table()),
                {
                    let wb = wb.clone();
                    cmd(commands::FILE_EXPORT, "Export figure…", move |_, cx| export_figure(&wb, cx))
                },
                {
                    let wb = wb.clone();
                    cmd(commands::TABLE_SAVE, "Save table as new file…", move |_, cx| save_table(&wb, cx))
                },
                {
                    let wb = wb.clone();
                    cmd(commands::SESSION_OPEN, "Open session…", move |_, cx| open_session(&wb, cx))
                },
                {
                    let wb = wb.clone();
                    cmd(commands::SESSION_SAVE, "Save session…", move |_, cx| save_session(&wb, cx))
                },
                cmd(commands::UNDO, "Undo", |_, _| {}),
                cmd(commands::REDO, "Redo", |_, _| {}),
                change("data.refresh", "Refresh operations", |vm| {
                    let _ = vm.refresh();
                }),
                change("data.run_anyway", "Run even if memory may run out", |vm| vm.toggle_run_anyway()),
                run_cmd("stats.welch_anova", "Welch's ANOVA", StatOp::WelchAnova),
                run_cmd("stats.describe", "Describe", StatOp::Describe),
                run_cmd("stats.welch", "Pairwise Welch t-test", StatOp::PairwiseWelch),
                run_cmd("stats.anova", "One-way ANOVA", StatOp::OneWayAnova),
                run_cmd("stats.kruskal", "Kruskal–Wallis", StatOp::KruskalWallis),
                run_cmd("stats.shapiro", "Shapiro–Wilk normality", StatOp::ShapiroWilk),
                run_cmd("stats.tukey", "Tukey HSD", StatOp::TukeyHsd),
                change(commands::FIGURE_GENERATE, "Generate figure", |vm| vm.add_generated_figure()),
                change("figure.theme.nature", "Theme: Nature", |vm| vm.set_figure_theme(ThemeName::Nature)),
                change("figure.theme.science", "Theme: Science", |vm| vm.set_figure_theme(ThemeName::Science)),
                change("figure.theme.cell", "Theme: Cell", |vm| vm.set_figure_theme(ThemeName::Cell)),
                change("figure.theme.minimal", "Theme: Minimal", |vm| vm.set_figure_theme(ThemeName::Minimal)),
            ]);

            {
                let r = registry.clone();
                let weak = code_view.downgrade();
                code_view.update(cx, |w, _| w.register(&r, weak));
                let r_sub = registry.clone();
                let (wb_s, doc) = (wb.clone(), pipeline_view.read(cx).doc().clone());
                cx.subscribe(&code_view, move |ws, ev: &CodeEvent, cx| match ev {
                    CodeEvent::ScriptsChanged => {
                        let weak = ws.downgrade();
                        ws.update(cx, |w, _| w.register(&r_sub, weak));
                        wb_s.update(cx, |w, cx| {
                            w.vm.reload_scripts();
                            cx.notify();
                        });
                        doc.update(cx, |d, cx| d.refresh_catalog(cx));
                    }
                    CodeEvent::AddToPipeline(node) => {
                        wb_s.update(cx, |w, _| w.vm.reload_scripts());
                        let added = doc.update(cx, |d, cx| {
                            d.refresh_catalog(cx);
                            pipeline::host::add_script(d, &node.script, cx)
                        });
                        wb_s.update(cx, |w, cx| {
                            match added {
                                Ok(()) => cx.emit(WorkbenchEvent::ShowPipeline),
                                Err(e) => w.vm.error = Some(e),
                            }
                            cx.notify();
                        });
                    }
                    CodeEvent::Finished { .. } => {}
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
                WorkspaceSpec::new("explore", "Explore", standard::EXPLORE, explore_view)
                    .hint("Curate tables with steps, quick plots & Code")
                    .menus(menus(vec![("Table", vec![commands::FILE_CLOSE, "data.refresh", "data.run_anyway"])]))
                    .drawer(side_drawer),
                WorkspaceSpec::new("statistics", "Statistics", standard::ANALYSIS, stats_view)
                    .hint("Plot, test and model the table")
                    .menus(menus(vec![
                        (
                            "Analysis",
                            vec!["stats.welch_anova", "stats.anova", "stats.kruskal", "stats.shapiro", "stats.tukey"],
                        ),
                        ("Table", vec![commands::FILE_CLOSE, "data.refresh", "data.run_anyway"]),
                    ])),
                WorkspaceSpec::new("figures", "Figures", standard::FILE_IMAGE, figures_view)
                    .hint("Gallery & figure container")
                    .menus(menus(vec![
                        ("Figure", vec![commands::FIGURE_GENERATE, commands::FILE_EXPORT]),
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
                MenuItem::submenu("Open recent", vec![MenuItem::command(commands::RECENT_CLEAR)]),
                MenuItem::command(commands::TABLE_SAVE),
                MenuItem::command(commands::SESSION_OPEN),
                MenuItem::command(commands::SESSION_SAVE),
                MenuItem::command(commands::FILE_CLOSE),
                MenuItem::command(commands::FILE_EXPORT),
            ];
            spec.edit_menu = vec![MenuItem::command(commands::UNDO), MenuItem::command(commands::REDO)];
            spec.help_menu = vec![
                MenuItem::command(commands::WELCOME),
                MenuItem::Label(format!("garnish {}", env!("CARGO_PKG_VERSION")).into()),
            ];
            spec.settings.push(settings::compute_section(wb.clone()));
            // ty, ruff, rust-analyzer for the Code workspace and Explore's cell: found, their health,
            // Install (kitchen's Programs › Language servers page; loading it sets the Python tools'
            // choices for the process). A browser runs no programs.
            #[cfg(not(target_family = "wasm"))]
            if let Some(file) = python_tools_path() {
                spec.programs.push(kitchen_editor::language_servers_page::page(file));
            }
            spec.meters = true;

            kitchen_pipeline::PipelineWorkspace::register(pipeline_view.downgrade(), &registry);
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
            let shell_entity = cx.new(|cx| Shell::new(spec, window, cx));

            let (shell_w, home_w, pal_w) = (shell_entity.downgrade(), home_view.clone(), palette_modal.clone());
            window
                .subscribe(&wb, cx, move |wb_e, e: &WorkbenchEvent, window, cx| {
                    let e = *e;
                    let home = home_w.clone();
                    let pal = pal_w.clone();
                    let _ = shell_w.update(cx, |s, cx| match e {
                        WorkbenchEvent::TableOpened => {
                            s.set_overlay(None, window, cx);
                            s.set_workspace("explore", cx);
                        }
                        WorkbenchEvent::DismissHome => s.set_overlay(None, window, cx),
                        WorkbenchEvent::ShowHome => s.set_overlay(Some(home.into()), window, cx),
                        WorkbenchEvent::OpenPicker => s.open_picker(window, cx),
                        WorkbenchEvent::ShowData => {
                            s.set_overlay(None, window, cx);
                            s.set_workspace("explore", cx);
                        }
                        WorkbenchEvent::ShowStatistics => {
                            s.set_overlay(None, window, cx);
                            s.set_workspace("statistics", cx);
                        }
                        WorkbenchEvent::ShowFigures => {
                            s.set_overlay(None, window, cx);
                            s.set_workspace("figures", cx);
                        }
                        WorkbenchEvent::ShowPipeline => {
                            s.set_overlay(None, window, cx);
                            s.set_workspace("pipeline", cx);
                        }
                        WorkbenchEvent::ShowCode => {
                            s.set_overlay(None, window, cx);
                            s.set_workspace("code", cx);
                            // A script waiting (the table's steps, converted) opens
                            if let Some(path) = wb_e.update(cx, |w, _| w.open_script.take()) {
                                let _ = code_w.update(cx, |c, cx| c.open_path(&path, window, cx));
                            }
                        }
                        WorkbenchEvent::ClosePalette => s.set_overlay(None, window, cx),
                        WorkbenchEvent::OpenPaletteCreator => {
                            s.set_overlay(Some(pal.into()), window, cx);
                        }
                    });
                })
                .detach();

            if show_home_on_start {
                shell_entity.update(cx, |s, cx| s.set_overlay(Some(home_view.into()), window, cx));
            }
            (shell_entity, registry)
        },
        |window, shell, registry: Registry, cx| {
            for bad in registry.bind_keys(None, cx) {
                eprintln!("key not bound: {bad}");
            }
            (window, shell)
        },
    )
}
