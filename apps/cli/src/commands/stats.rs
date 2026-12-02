//! `garnish describe` and `garnish test`: shortcuts for the common questions, run as the ops
//! `garnish run` runs (`garnish:describe`, `garnish:ttest`, …).

use std::path::PathBuf;

use clap::{Args, ValueEnum};
use garnish::io::read_table;

use super::run::{finish, run_op};

/// Which table and which columns.
#[derive(Args, Debug)]
pub struct Columns {
    /// The table (.csv, .tsv or .parquet)
    input: PathBuf,
    /// The measured column
    #[arg(long)]
    value: String,
    /// Grouping columns (repeat for several)
    #[arg(long)]
    by: Vec<String>,
    /// Write the result table here (.csv, .tsv or .parquet) instead of printing it
    #[arg(short, long)]
    output: Option<PathBuf>,
}

impl Columns {
    fn params(&self) -> Vec<(String, String)> {
        let mut p = vec![("value".to_string(), self.value.clone())];
        if !self.by.is_empty() {
            p.push(("by".into(), self.by.join(", ")));
        }
        p
    }
}

#[derive(Args, Debug)]
pub struct DescribeArgs {
    #[command(flatten)]
    columns: Columns,
    /// Confidence level of the mean's interval
    #[arg(long, default_value_t = 0.95)]
    confidence: f64,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum TestKind {
    /// Welch's t-test (two groups, no equal-variance assumption)
    Welch,
    /// Student's t-test (two groups, equal variances)
    Student,
    /// Mann–Whitney U (two groups)
    MannWhitney,
    /// One-way ANOVA (two or more groups)
    Anova,
    /// Welch's ANOVA (two or more groups, variances may differ)
    WelchAnova,
    /// Kruskal–Wallis H (two or more groups)
    Kruskal,
    /// Every pair of groups, p-values corrected
    Pairwise,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum Side {
    TwoSided,
    Less,
    Greater,
}

#[derive(Clone, Copy, Debug, ValueEnum)]
pub enum CorrectionKind {
    None,
    Bonferroni,
    Holm,
    Sidak,
    Fdr,
}

#[derive(Args, Debug)]
pub struct TestArgs {
    #[command(flatten)]
    columns: Columns,
    #[arg(long, value_enum, default_value = "welch")]
    test: TestKind,
    /// For two groups: the alternative hypothesis
    #[arg(long, value_enum, default_value = "two-sided")]
    alternative: Side,
    /// For pairwise: the correction of the p-values
    #[arg(long, value_enum, default_value = "holm")]
    correction: CorrectionKind,
    /// For pairwise: Welch's t-test (default) or Mann–Whitney for each pair
    #[arg(long)]
    rank: bool,
}

pub fn describe(args: DescribeArgs) -> anyhow::Result<()> {
    let table = read_table(&args.columns.input)?;
    let mut p = args.columns.params();
    p.push(("confidence".into(), args.confidence.to_string()));
    finish(run_op("describe", &p, &table)?, &args.columns.input, args.columns.output.as_deref())
}

pub fn test(args: TestArgs) -> anyhow::Result<()> {
    let table = read_table(&args.columns.input)?;
    let mut p = args.columns.params();
    let alternative = match args.alternative {
        Side::TwoSided => "two-sided",
        Side::Less => "less",
        Side::Greater => "greater",
    };
    let op = match args.test {
        TestKind::Welch | TestKind::Student => {
            p.push(("equal_var".into(), matches!(args.test, TestKind::Student).to_string()));
            p.push(("alternative".into(), alternative.into()));
            "ttest"
        }
        TestKind::MannWhitney => {
            p.push(("alternative".into(), alternative.into()));
            "mann_whitney"
        }
        TestKind::Anova => "anova",
        TestKind::WelchAnova => "welch_anova",
        TestKind::Kruskal => "kruskal",
        TestKind::Pairwise => {
            let correction = match args.correction {
                CorrectionKind::None => "none",
                CorrectionKind::Bonferroni => "bonferroni",
                CorrectionKind::Holm => "holm",
                CorrectionKind::Sidak => "sidak",
                CorrectionKind::Fdr => "fdr",
            };
            p.push(("correction".into(), correction.into()));
            p.push(("rank".into(), args.rank.to_string()));
            "pairwise"
        }
    };
    finish(run_op(op, &p, &table)?, &args.columns.input, args.columns.output.as_deref())
}
