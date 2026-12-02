//! How a plot is drawn: by the grammar (a [`Figure`](crate::Figure) of layers) or as a gallery
//! [`Chart`](crate::Chart).

use crate::gallery::ChartKind;

use super::PlotKind;

impl PlotKind {
    /// Its gallery chart; `None` when the grammar draws it. `three_d`: a third measure is mapped
    /// (a scatter becomes the 3-D projection).
    pub fn chart_kind(self, three_d: bool) -> Option<ChartKind> {
        use PlotKind as P;
        Some(match self {
            P::Scatter | P::Bubble if three_d => ChartKind::Scatter3d,
            P::Density => ChartKind::Density,
            P::Ridgeline => ChartKind::Ridgeline,
            P::Qq => ChartKind::Qq,
            P::Heatmap => ChartKind::Heatmap,
            P::Correlogram => ChartKind::Correlogram,
            P::Density2d => ChartKind::Density2d,
            P::Lollipop => ChartKind::Lollipop,
            P::CircularBar => ChartKind::CircularBar,
            P::Radar => ChartKind::Radar,
            P::Parallel => ChartKind::Parallel,
            P::GroupedStackedBar => ChartKind::GroupedStackedBar,
            P::Wordcloud => ChartKind::Wordcloud,
            P::Pie => ChartKind::Pie,
            P::Doughnut => ChartKind::Doughnut,
            P::Treemap => ChartKind::Treemap,
            P::Waffle => ChartKind::Waffle,
            P::CircularPacking => ChartKind::CircularPacking,
            P::Area => ChartKind::Area,
            P::StackedArea => ChartKind::StackedArea,
            P::Streamchart => ChartKind::Streamchart,
            P::Dendrogram => ChartKind::Dendrogram,
            P::Sankey => ChartKind::Sankey,
            P::Chord => ChartKind::Chord,
            P::Arc => ChartKind::Arc,
            P::Network => ChartKind::Network,
            P::EdgeBundling => ChartKind::EdgeBundling,
            // Box, violin, beeswarm, bar, histogram, scatter, bubble, lines
            _ => return None,
        })
    }

    /// The grammar draws it.
    pub fn is_grammar(self) -> bool {
        self.chart_kind(false).is_none()
    }
}
