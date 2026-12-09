//! The start screen: kitchen-shell's [`Home`], as every neuro-kitchen app shows it, filled with
//! garnish's ways in (a table, a benchmark dataset, a recent file). Shown on launch without a
//! table and over the workspaces from Help → Welcome and Data's empty state; a table opened
//! closes it.

use gpui::assets::IconName;
use gpui::component::h_flex;
use gpui::{Context, IntoElement, ParentElement as _, Render, Styled as _, Window, div, px};
use kitchen_shell::home::{Home, HomeAction, HomeEntry, HomeList};
use kitchen_ui::theme::{self, color};

use garnish_app_viewmodels::ExampleKind;

use crate::ui::status_dot;
use crate::{SharedVm, Workbench, WorkbenchEvent};

/// The start screen, drawn over the workspaces (the shell's overlay).
pub struct HomeScreen {
    vm: SharedVm,
}

impl HomeScreen {
    pub fn new(vm: SharedVm, cx: &mut Context<Self>) -> Self {
        cx.observe(&vm, |_, _, cx| cx.notify()).detach();
        Self { vm }
    }
}

/// A reading of this computer: a dot (green when it is as it should be) and its text.
fn reading(text: String, ok: bool) -> impl IntoElement {
    h_flex()
        .gap(px(theme::XS))
        .items_center()
        .child(status_dot(if ok { color::success() } else { color::warning() }))
        .child(div().text_xs().text_color(color::text_muted()).child(text))
}

impl Render for HomeScreen {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let vm = &self.vm.read(cx).vm;
        let wb = self.vm.clone();
        let open = {
            let wb = wb.clone();
            HomeAction::new("home-open", IconName::FolderOpen, "Open table…", move |_, cx| {
                wb.update(cx, |_, cx| cx.emit(WorkbenchEvent::OpenPicker))
            })
            .tooltip("CSV, TSV, Parquet, Arrow IPC, Feather, JSON, NDJSON or Zarr")
        };
        let close = {
            let wb = wb.clone();
            HomeAction::new("home-close", IconName::Close, "Close", move |_, cx| {
                wb.update(cx, |_, cx| cx.emit(WorkbenchEvent::DismissHome))
            })
            .tooltip("Back to the workspaces (Help → Welcome brings this back)")
        };

        let recent = vm.opened_paths.iter().map(|path| {
            let (wb, p) = (wb.clone(), path.clone());
            let name =
                path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
            let folder = path.parent().map(|d| d.display().to_string()).unwrap_or_default();
            HomeEntry::new(IconName::File, name, folder, move |_, cx| Workbench::open(&wb, p.clone(), cx))
        });
        // The classic datasets bundled with garnish (iris, penguins…): a table to try every test on
        let samples = ExampleKind::ALL.into_iter().map(|kind| {
            let wb = wb.clone();
            HomeEntry::new(IconName::Table, kind.title(), kind.subtitle(), move |_, cx| {
                wb.update(cx, |w, cx| {
                    w.vm.load_example(kind);
                    cx.emit(WorkbenchEvent::TableOpened);
                    cx.notify();
                })
            })
        });

        let computer = h_flex()
            .gap(px(theme::LG))
            .flex_wrap()
            .justify_center()
            .child(reading(format!("Drawing: {}", vm.system.drawing), true))
            .child(reading(format!("{} threads", vm.system.threads), vm.system.threads > 1))
            .child(reading(format!("Compute: {}", vm.system.compute), true))
            .child(reading(format!("{} operations", vm.ops.len()), !vm.ops.is_empty()))
            .child(reading("Files stay on this computer".into(), true));

        Home::new("garnish", "Statistics and figures for scientific results: open a table, test, draw.")
            .action(open)
            .action(close)
            .notice(vm.error.clone())
            .list(HomeList::new("Recent").empty("Nothing yet.").entries(recent))
            .list(HomeList::new("Samples").entries(samples))
            .child(computer)
            .hint("Ctrl+K searches every action")
    }
}
