//! GPUI views for garnish on the shared `kitchen-shell` frame, `kitchen-editor::CodeWorkspace`,
//! and `kitchen-shell::container` (kitchen decision 0010 & `knowledge/app-design`).

extern crate gpui_kit as gpui;

pub mod code_console;
pub mod explore_view;
pub mod figures_view;
pub mod palette_view;
pub mod pipeline_figure;
pub mod pipeline_host;
pub mod plot_canvas;
pub mod plot_icons;
pub mod plot_settings;
pub mod screens;
pub mod settings_view;
pub mod shell;
pub mod statistics_view;
pub mod studio_dock;
pub mod ui;
pub mod workbench;

pub use screens::{AnalysesScreen, DataScreen, TablesSidePane, WelcomeOverlay};
pub use shell::{bind_keys, file_kinds, open_shell};
pub use workbench::{SharedVm, Workbench, WorkbenchEvent};

pub(crate) use ui::{muted, render_table_grid, section_label};
pub(crate) use workbench::export_figure;
