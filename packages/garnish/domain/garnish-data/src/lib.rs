//! Garnish's domain types, mapped onto `kitchen-contract` (`table`, `figure`, and namespaced
//! `garnish:*` types).

use kitchen_contract::{Format, Type};
use serde::{Deserialize, Serialize};

/// The application's short namespace in `kitchen-contract` and `.garnish/` workspaces.
pub const APP: &str = "garnish";

/// Port types flowing between garnish operations.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortType {
    /// A tabular dataset (Parquet / CSV / TSV).
    Table,
    /// A figure (`plot-json` grammar of graphics + SVG).
    Figure,
    /// A statistical test result table (`garnish:stats`).
    Stats,
    /// A fitted curve or dimensionality-reduction model (`garnish:fit`).
    Fit,
}

impl PortType {
    pub const ALL: [PortType; 4] = [PortType::Table, PortType::Figure, PortType::Stats, PortType::Fit];

    pub fn name(self) -> &'static str {
        match self {
            PortType::Table => "table",
            PortType::Figure => "figure",
            PortType::Stats => "garnish:stats",
            PortType::Fit => "garnish:fit",
        }
    }

    pub fn contract(self) -> Type {
        Type::new(self.name())
    }

    pub fn default_format(self) -> Format {
        match self {
            PortType::Table | PortType::Stats => Format("parquet".into()),
            PortType::Figure => Format("svg".into()),
            PortType::Fit => Format("json".into()),
        }
    }
}

/// How `kitchen-scripts` reads garnish scripts (`@garnish.op` or `@kitchen.op`).
pub fn script_options() -> kitchen_scripts::Options {
    let types: Vec<&str> = PortType::ALL.iter().map(|p| p.name()).collect();
    kitchen_scripts::Options::new(APP, &types, PortType::Table.name())
}
