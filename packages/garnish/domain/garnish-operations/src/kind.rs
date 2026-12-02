//! What question an op answers.

/// What question an op answers: the guide picks ops by it, and a provider (statsmodels, R)
/// offers ops of the same kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Kind {
    /// Centre and spread.
    Describe,
    /// Whether values are normal.
    Normality,
    /// Two independent groups.
    CompareTwo,
    /// Two paired measurements.
    ComparePaired,
    /// One sample against a value.
    CompareOne,
    /// Two or more independent groups.
    CompareMany,
    /// Conditions measured on the same subjects.
    CompareRepeated,
    /// Two factors.
    CompareFactorial,
    /// Which pairs differ, after an omnibus test.
    PostHoc,
    /// Two numeric measures together.
    Relationship,
    /// A curve or line through x and y.
    Model,
    /// Time to an event.
    Survival,
    /// Groups of rows.
    Cluster,
    /// Fewer columns that keep the variation.
    Reduce,
    /// A table curated (filtered, sorted, derived).
    Curate,
    /// A figure.
    Figure,
}

impl Kind {
    /// Its group in the Analysis pane.
    pub fn group(self) -> &'static str {
        match self {
            Kind::Describe | Kind::Normality => "Describe",
            Kind::CompareTwo
            | Kind::ComparePaired
            | Kind::CompareOne
            | Kind::CompareMany
            | Kind::CompareRepeated
            | Kind::CompareFactorial
            | Kind::PostHoc => "Tests",
            Kind::Relationship | Kind::Model | Kind::Survival => "Models",
            Kind::Cluster => "Clusters",
            Kind::Reduce => "Reductions",
            Kind::Curate => "Tables",
            Kind::Figure => "Figures",
        }
    }
}
