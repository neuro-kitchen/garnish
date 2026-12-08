//! garnish's part of kitchen's Console ([`kitchen_editor::ConsoleView`]): the open tables by name,
//! and the tables code hands over.

use std::rc::Rc;

use gpui::{App, AppContext as _, Entity, Window};
use kitchen_editor::{ConsoleHost, ConsoleView, Sent, Variables};

use crate::{SharedVm, WorkbenchEvent};

struct GarnishConsole {
    wb: SharedVm,
}

impl ConsoleHost for GarnishConsole {
    fn variables(&self, cx: &App) -> Box<dyn Variables> {
        Box::new(self.wb.read(cx).vm.console_tables())
    }

    fn open(&self, name: &str, cx: &mut App) {
        self.wb.update(cx, |w, cx| {
            w.vm.open_variable(name);
            cx.emit(WorkbenchEvent::ShowData);
            cx.notify();
        });
    }

    fn sent(&self, tables: Vec<Sent>, cx: &mut App) {
        self.wb.update(cx, |w, cx| {
            w.vm.take_sent(tables);
            cx.notify();
        });
    }
}

/// A Console on the open tables.
pub fn console(wb: &SharedVm, window: &mut Window, cx: &mut App) -> Entity<ConsoleView> {
    wb.update(cx, |w, _| w.vm.restore_variables());
    let vm = &wb.read(cx).vm;
    let (folder, dir) = (vm.workspace.clone(), vm.console_dir());
    let host = Rc::new(GarnishConsole { wb: wb.clone() });
    let view = cx.new(|cx| ConsoleView::new(host, folder, dir, window, cx));
    let watch = view.downgrade();
    // Tables opened or changed: the variables list follows
    cx.observe(wb, move |_, cx| {
        let _ = watch.update(cx, |_, cx| cx.notify());
    })
    .detach();
    view
}
