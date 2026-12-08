//! Every plot garnish draws (with lienzo), declared once: its family, its name and hint for people, the column
//! inputs it takes (by role, as operations declare theirs) and how it is drawn (a layered
//! [`Figure`](lienzo::Figure) or a gallery [`Chart`](lienzo::Chart)). Front ends draw their plot
//! pickers and input fields from this; nothing else lists plots.
//!
//! | File | What |
//! |---|---|
//! | [`brackets`] | significance brackets from garnish's pairwise tests, drawn by lienzo |
//! | [`describe`] | family, label, hint |
//! | [`inputs`] | the column inputs and the options each plot has |
//! | [`draw`] | grammar or gallery |

pub mod brackets;
pub mod describe;
pub mod draw;
pub mod inputs;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// A plot, grouped as the R Graph Gallery groups them (maps left out). PCA, ICA and clustering
/// are not plots: they add columns (`PC1`, `cluster`) that any plot can map.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlotKind {
    // Distribution
    #[default]
    Box,
    Violin,
    Density,
    Histogram,
    Ridgeline,
    #[serde(alias = "strip")]
    Beeswarm,
    Qq,
    // Correlation
    Scatter,
    Heatmap,
    Correlogram,
    Bubble,
    ConnectedScatter,
    Density2d,
    // Ranking
    Bar,
    Radar,
    Wordcloud,
    Parallel,
    Lollipop,
    CircularBar,
    // Part of a whole
    GroupedStackedBar,
    Treemap,
    Doughnut,
    Pie,
    Dendrogram,
    CircularPacking,
    Waffle,
    // Evolution
    Line,
    Area,
    StackedArea,
    Streamchart,
    TimeSeries,
    // Flow
    Chord,
    Network,
    Sankey,
    Arc,
    EdgeBundling,
}

/// The families plots are listed under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Family {
    Distribution,
    Correlation,
    Ranking,
    PartOfWhole,
    Evolution,
    Flow,
}

impl Family {
    pub const ALL: [Self; 6] =
        [Self::Distribution, Self::Correlation, Self::Ranking, Self::PartOfWhole, Self::Evolution, Self::Flow];

    pub fn label(self) -> &'static str {
        match self {
            Self::Distribution => "Distribution",
            Self::Correlation => "Correlation",
            Self::Ranking => "Ranking",
            Self::PartOfWhole => "Part of a whole",
            Self::Evolution => "Evolution",
            Self::Flow => "Flow",
        }
    }

    /// Its plots, in the catalog's order.
    pub fn plots(self) -> Vec<PlotKind> {
        PlotKind::ALL.into_iter().filter(|p| p.family() == self).collect()
    }
}

impl PlotKind {
    /// Every plot, family by family.
    pub const ALL: [Self; 36] = [
        Self::Box,
        Self::Violin,
        Self::Density,
        Self::Histogram,
        Self::Ridgeline,
        Self::Beeswarm,
        Self::Qq,
        Self::Scatter,
        Self::Heatmap,
        Self::Correlogram,
        Self::Bubble,
        Self::ConnectedScatter,
        Self::Density2d,
        Self::Bar,
        Self::Radar,
        Self::Wordcloud,
        Self::Parallel,
        Self::Lollipop,
        Self::CircularBar,
        Self::GroupedStackedBar,
        Self::Treemap,
        Self::Doughnut,
        Self::Pie,
        Self::Dendrogram,
        Self::CircularPacking,
        Self::Waffle,
        Self::Line,
        Self::Area,
        Self::StackedArea,
        Self::Streamchart,
        Self::TimeSeries,
        Self::Chord,
        Self::Network,
        Self::Sankey,
        Self::Arc,
        Self::EdgeBundling,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plot_has_a_family_inputs_and_a_way_to_draw() {
        for kind in PlotKind::ALL {
            assert!(!kind.label().is_empty() && !kind.hint().is_empty());
            assert!(Family::ALL.contains(&kind.family()));
            assert!(!kind.inputs().is_empty(), "{kind:?} takes no columns");
            // A gallery plot's chart, or the grammar
            let _ = kind.chart_kind(false);
        }
        let listed: usize = Family::ALL.iter().map(|f| f.plots().len()).sum();
        assert_eq!(listed, PlotKind::ALL.len());
    }

    #[test]
    fn old_names_still_read() {
        let k: PlotKind = serde_json::from_str("\"strip\"").unwrap();
        assert_eq!(k, PlotKind::Beeswarm);
        assert_eq!(serde_json::to_string(&PlotKind::Density2d).unwrap(), "\"density2d\"");
    }
}

/// A table as lienzo draws it: its Arrow arrays, each column's unit and label in the field
/// metadata (axis titles come from them).
pub fn data(table: &garnish_core::Table) -> Result<lienzo::Data, lienzo::PlotError> {
    table.to_batch().map(lienzo::Data::from).map_err(|e| lienzo::PlotError::Data(e.to_string()))
}
