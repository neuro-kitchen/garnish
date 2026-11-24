//! `garnish describe` and `garnish test`: answers without writing an analysis file.

use std::path::PathBuf;

use clap::{Args, ValueEnum};
use garnish::core::Table;
use garnish::io::{read_table, write_table};
use garnish::ops::corrections::Correction;
use garnish::ops::describe::{Describe, describe_table};
use garnish::ops::dist::Alternative;
use garnish::ops::pairwise::{PairTest, Pairwise, pairwise_table};
use garnish::ops::result::results_table;
use garnish::ops::{anova, nonparametric, ttest};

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
    #[arg(long, value_enum, default_value = "two-sided")]
    alternative: Side,
    /// For pairwise: the correction of the p-values
    #[arg(long, value_enum, default_value = "holm")]
    correction: CorrectionKind,
    /// For pairwise: Welch's t-test (default) or Mann–Whitney for each pair
    #[arg(long)]
    rank: bool,
}

/// The two groups of a two-sample test, or why there are not two.
fn two<'a>(slices: &[&'a [f64]], labels: &[String]) -> anyhow::Result<(&'a [f64], &'a [f64])> {
    anyhow::ensure!(
        slices.len() == 2,
        "this test compares two groups; --by gives {}: {}",
        slices.len(),
        labels.join(", ")
    );
    Ok((slices[0], slices[1]))
}

fn finish(table: &Table, output: Option<&PathBuf>) -> anyhow::Result<()> {
    match output {
        Some(path) => {
            write_table(table, path)?;
            println!("{} rows → {}", table.height(), path.display());
        }
        None => println!("{}", table.frame()),
    }
    Ok(())
}

pub fn describe(args: DescribeArgs) -> anyhow::Result<()> {
    let table = read_table(&args.columns.input)?;
    let by: Vec<&str> = args.columns.by.iter().map(String::as_str).collect();
    let result = describe_table(&table, &args.columns.value, &by, Describe { confidence: args.confidence })?;
    finish(&result, args.columns.output.as_ref())
}

pub fn test(args: TestArgs) -> anyhow::Result<()> {
    let table = read_table(&args.columns.input)?;
    let by: Vec<&str> = args.columns.by.iter().map(String::as_str).collect();
    let alternative = match args.alternative {
        Side::TwoSided => Alternative::TwoSided,
        Side::Less => Alternative::Less,
        Side::Greater => Alternative::Greater,
    };
    let groups = table.groups(&args.columns.value, &by)?;
    let labels: Vec<String> = groups.iter().map(|g| g.label()).collect();
    let slices: Vec<&[f64]> = groups.iter().map(|g| g.values.as_slice()).collect();
    let settings = ttest::TTest { alternative, ..ttest::TTest::default() };
    let result = match args.test {
        TestKind::Welch | TestKind::Student => {
            let (a, b) = two(&slices, &labels)?;
            ttest::two_sample(a, b, matches!(args.test, TestKind::Student), settings)?
        }
        TestKind::MannWhitney => {
            let (a, b) = two(&slices, &labels)?;
            nonparametric::mann_whitney(a, b, alternative)?
        }
        TestKind::Anova => anova::one_way(&slices)?,
        TestKind::Kruskal => nonparametric::kruskal_wallis(&slices)?,
        TestKind::Pairwise => {
            let correction = match args.correction {
                CorrectionKind::None => Correction::None,
                CorrectionKind::Bonferroni => Correction::Bonferroni,
                CorrectionKind::Holm => Correction::Holm,
                CorrectionKind::Sidak => Correction::Sidak,
                CorrectionKind::Fdr => Correction::BenjaminiHochberg,
            };
            let test = if args.rank { PairTest::MannWhitney } else { PairTest::Welch };
            let result = pairwise_table(&table, &args.columns.value, &by, Pairwise { test, correction })?;
            return finish(&result, args.columns.output.as_ref());
        }
    };
    let comparison = if labels.len() == 2 { format!("{} vs {}", labels[0], labels[1]) } else { labels.join(", ") };
    finish(&results_table(&[(comparison, result)])?, args.columns.output.as_ref())
}
