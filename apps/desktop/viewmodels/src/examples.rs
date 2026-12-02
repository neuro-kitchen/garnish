//! The example datasets the welcome screen offers.

use garnish_core::Table;
use garnish_plot::scene::{Scene, Shape};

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

    /// Clean, minimalist Okabe–Ito vector glyph for the homepage cards (no axis chrome).
    pub fn preview_glyph(self) -> Scene {
        let mut shapes = Vec::new();
        match self {
            Self::Iris => {
                // Three Okabe-Ito clusters/boxplots (setosa, versicolor, virginica)
                let specs = [
                    (46.0, 56.0, 80.0, 68.0, 42.0, 92.0, "#0072b2"),
                    (116.0, 36.0, 62.0, 48.0, 22.0, 74.0, "#e69f00"),
                    (186.0, 20.0, 48.0, 34.0, 10.0, 60.0, "#009e73"),
                ];
                for (cx, top, bot, med, w_top, w_bot, col) in specs {
                    let c = col.to_string();
                    shapes.push(Shape::Line {
                        points: vec![(cx, w_top), (cx, top)],
                        stroke: c.clone(),
                        width: 1.5,
                        opacity: 1.0,
                    });
                    shapes.push(Shape::Line {
                        points: vec![(cx, bot), (cx, w_bot)],
                        stroke: c.clone(),
                        width: 1.5,
                        opacity: 1.0,
                    });
                    shapes.push(Shape::Rect {
                        x: cx - 16.0,
                        y: top,
                        width: 32.0,
                        height: bot - top,
                        fill: "none".into(),
                        opacity: 0.0,
                        stroke: Some((c.clone(), 1.8)),
                    });
                    shapes.push(Shape::Line {
                        points: vec![(cx - 16.0, med), (cx + 16.0, med)],
                        stroke: c,
                        width: 2.0,
                        opacity: 1.0,
                    });
                }
            }
            Self::ToothGrowth => {
                // Two dose-response curves (OJ & VC across 0.5, 1.0, 2.0 mg)
                let oj = vec![(44.0, 68.0), (120.0, 36.0), (196.0, 22.0)];
                let vc = vec![(44.0, 86.0), (120.0, 54.0), (196.0, 24.0)];
                shapes.push(Shape::Line { points: oj.clone(), stroke: "#e69f00".into(), width: 2.2, opacity: 1.0 });
                shapes.push(Shape::Line { points: vc.clone(), stroke: "#0072b2".into(), width: 2.2, opacity: 1.0 });
                for &(x, y) in &oj {
                    shapes.push(Shape::Circle { cx: x, cy: y, r: 4.0, fill: "#e69f00".into(), opacity: 1.0 });
                }
                for &(x, y) in &vc {
                    shapes.push(Shape::Circle { cx: x, cy: y, r: 4.0, fill: "#0072b2".into(), opacity: 1.0 });
                }
            }
            Self::StudentSleep => {
                // Paired slopegraph lines (Drug 1 -> Drug 2)
                let pairs =
                    [(78.0, 58.0), (70.0, 48.0), (62.0, 42.0), (54.0, 34.0), (46.0, 28.0), (84.0, 66.0), (38.0, 22.0)];
                for (y0, y1) in pairs {
                    shapes.push(Shape::Line {
                        points: vec![(54.0, y0), (186.0, y1)],
                        stroke: "#88919c".into(),
                        width: 1.2,
                        opacity: 0.75,
                    });
                    shapes.push(Shape::Circle { cx: 54.0, cy: y0, r: 3.5, fill: "#0072b2".into(), opacity: 1.0 });
                    shapes.push(Shape::Circle { cx: 186.0, cy: y1, r: 3.5, fill: "#e69f00".into(), opacity: 1.0 });
                }
            }
        }
        Scene { width: 240.0, height: 104.0, background: "none".into(), font_family: "IBM Plex Sans".into(), shapes }
    }
}
