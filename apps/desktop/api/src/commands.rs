//! The ids of the app's commands (kitchen-shell's `Registry`): the same id runs a command from a
//! menu, a key, the command palette, the command line and an agent.

/// Opens a saved session (`session.json`).
pub const SESSION_OPEN: &str = "session.open";
/// Saves the session.
pub const SESSION_SAVE: &str = "session.save";
/// Saves the table as a new file (raw data is never written).
pub const TABLE_SAVE: &str = "table.save";
/// Exports the open figure (SVG, PDF, PNG).
pub const FILE_EXPORT: &str = "file.export";
/// Closes the open file.
pub const FILE_CLOSE: &str = "file.close";
/// Clears the recent files.
pub const RECENT_CLEAR: &str = "file.recent.clear";
/// Undoes the last change.
pub const UNDO: &str = "edit.undo";
/// Redoes it.
pub const REDO: &str = "edit.redo";
/// Makes a figure from the current view.
pub const FIGURE_GENERATE: &str = "figure.generate";
/// Shows the start screen.
pub const WELCOME: &str = "help.welcome";
