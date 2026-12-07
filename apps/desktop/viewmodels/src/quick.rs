//! The quick plot and the quick pipeline's steps.

/// Interactive plot geometry choice in the Figures workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickPlot {
    Boxplot,
    Violin,
    Points,
    Line,
    Bar,
}

impl QuickPlot {
    pub const ALL: [QuickPlot; 5] =
        [QuickPlot::Boxplot, QuickPlot::Violin, QuickPlot::Points, QuickPlot::Line, QuickPlot::Bar];

    pub fn label(self) -> &'static str {
        match self {
            Self::Boxplot => "Boxplot",
            Self::Violin => "Violin",
            Self::Points => "Scatter",
            Self::Line => "Line",
            Self::Bar => "Bar",
        }
    }
}

/// Statistical operations runnable directly from Statistics and Pipeline workspaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StatOp {
    WelchAnova,
    PairwiseWelch,
    OneWayAnova,
    KruskalWallis,
    TukeyHsd,
    ShapiroWilk,
    Describe,
}

impl StatOp {
    pub const ALL: [StatOp; 7] = [
        StatOp::WelchAnova,
        StatOp::PairwiseWelch,
        StatOp::OneWayAnova,
        StatOp::KruskalWallis,
        StatOp::TukeyHsd,
        StatOp::ShapiroWilk,
        StatOp::Describe,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::WelchAnova => "Welch's ANOVA",
            Self::PairwiseWelch => "Pairwise Welch t",
            Self::OneWayAnova => "One-way ANOVA",
            Self::KruskalWallis => "Kruskal–Wallis",
            Self::TukeyHsd => "Tukey HSD",
            Self::ShapiroWilk => "Shapiro–Wilk",
            Self::Describe => "Describe",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::WelchAnova => "Welch's heteroscedastic one-way ANOVA (unequal variances).",
            Self::PairwiseWelch => "Pairwise Welch's t-tests with Holm adjustment.",
            Self::OneWayAnova => "One-way analysis of variance (F-statistic and p-value).",
            Self::KruskalWallis => "Non-parametric rank-based comparison across groups.",
            Self::TukeyHsd => "Tukey honestly significant difference post-hoc comparisons.",
            Self::ShapiroWilk => "Test of normality on the selected numeric column.",
            Self::Describe => "Count, mean, SD, median, IQR, min and max per group.",
        }
    }
}

/// One step in the interactive Pipeline workspace.
#[derive(Debug, Clone)]
pub struct PipelineStep {
    pub id: usize,
    pub op: StatOp,
    pub last_headline: Option<String>,
}

/// An op's name for people ("Welch's ANOVA"), or its id when it is not garnish's.
pub fn op_title(id: &str) -> String {
    garnish_operations::defs()
        .into_iter()
        .find(|d| d.spec.id == id)
        .map(|d| d.spec.title)
        .unwrap_or_else(|| id.to_string())
}
