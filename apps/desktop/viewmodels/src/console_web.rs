//! A browser page has no Console (code runs on the desktop, or a server's Code workspace later):
//! the same names as `console.rs`, with nothing in them, so the screens have no `cfg` of their own.

use std::path::PathBuf;

use kitchen_scripts::{ColumnFile, Sent, Variable, Variables};

use crate::AppViewModel;

/// No tables for code on a page.
pub struct ConsoleTables;

impl Variables for ConsoleTables {
    fn list(&self) -> Vec<Variable> {
        Vec::new()
    }

    fn column(&self, variable: &str, _column: &str) -> Result<ColumnFile, String> {
        Err(format!("{variable}: code runs in the desktop app"))
    }
}

impl AppViewModel {
    /// None on a page.
    pub fn console_tables(&self) -> ConsoleTables {
        ConsoleTables
    }

    /// Nothing to keep on a page.
    pub fn save_variables(&self) {}

    /// Where the Console would keep its files.
    pub fn console_dir(&self) -> PathBuf {
        self.workspace.join(".garnish").join("console")
    }

    /// Nothing kept on a page.
    pub fn restore_variables(&mut self) {}

    /// A page takes no tables from code.
    pub fn take_sent(&mut self, _sent: Vec<Sent>) {
        self.error = Some("Code runs in the desktop app".into());
    }

    /// Nothing to open on a page.
    pub fn open_variable(&mut self, _name: &str) {}
}
