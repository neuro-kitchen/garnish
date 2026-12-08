//! The example datasets the start screen offers as Samples.

use garnish_core::Table;

use garnish_service::examples as datasets;

/// Bundled classic scientific benchmark datasets shown on the Data homepage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExampleKind {
    Iris,
    ToothGrowth,
    StudentSleep,
}

impl ExampleKind {
    pub const ALL: [ExampleKind; 3] = [ExampleKind::Iris, ExampleKind::ToothGrowth, ExampleKind::StudentSleep];

    pub fn title(self) -> &'static str {
        match self {
            Self::Iris => "Fisher's Iris",
            Self::ToothGrowth => "ToothGrowth",
            Self::StudentSleep => "Student's Sleep",
        }
    }

    pub fn subtitle(self) -> &'static str {
        match self {
            Self::Iris => "150 rows · sepal & petal · 3 species",
            Self::ToothGrowth => "60 rows · 2 supplements · 3 doses",
            Self::StudentSleep => "20 rows · 10 patients · paired t",
        }
    }

    /// Its name in an example's path (`example:iris`), as the runtime opens it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Iris => "iris",
            Self::ToothGrowth => "tooth_growth",
            Self::StudentSleep => "student_sleep",
        }
    }

    /// The path the runtime opens it by.
    pub fn path(self) -> String {
        format!("{}{}", garnish_service::EXAMPLE, self.name())
    }

    /// Generates the real in-memory [`Table`] for this benchmark dataset.
    pub fn build_table(self) -> Option<Table> {
        match self {
            Self::Iris => datasets::iris_table(),
            Self::ToothGrowth => datasets::tooth_growth_table(),
            Self::StudentSleep => datasets::student_sleep_table(),
        }
    }

}
