//! garnish's screens, one module each, and the overlays the shell shows.

pub mod analyses;
pub mod code;
pub mod data;
pub mod explore;
pub mod figures;
pub mod palette;
pub mod pipeline;
pub mod settings;
pub mod statistics;
pub mod tables_pane;
pub mod welcome;

pub use analyses::AnalysesScreen;
pub use data::DataScreen;
pub use tables_pane::TablesSidePane;
pub use welcome::WelcomeOverlay;
