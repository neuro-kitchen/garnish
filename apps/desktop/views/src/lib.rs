//! GPUI views for garnish on the shared `kitchen-shell` frame, `kitchen-editor::CodeWorkspace`,
//! and `kitchen-shell::container` (kitchen decision 0010 & `knowledge/app-design`).
//!
//! - [`app`]: the window (the shell, its workspaces and menus), the workbench every screen
//!   shares, and the studio dock.
//! - [`screens`]: one module per screen (data, explore, statistics, figures, analyses, pipeline,
//!   code, palette, settings, home: the shared start screen).
//! - [`ui`]: shared drawing pieces, and the plot canvas, icons and settings panel (`ui::plot`).

extern crate gpui_kit as gpui;

pub mod app;
pub mod screens;
pub mod ui;

pub use app::shell::{bind_keys, file_kinds, open_shell};
pub use app::workbench::{SharedVm, Workbench, WorkbenchEvent};
pub use screens::{AnalysesScreen, DataScreen, TablesSidePane, HomeScreen};

pub(crate) use app::workbench::export_figure;
pub(crate) use ui::{muted, render_table_grid, section_label};
