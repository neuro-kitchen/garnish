//! `garnish`: a thin command line over the library. Every analysis runs as an op of
//! `garnish-operations`, as in the app and a pipeline. Each command lives in its own module with its
//! own arguments (`commands/`); this file only parses, dispatches, and ends the process.

use clap::{Parser, Subcommand};
use garnish_cli::commands;

#[derive(Parser, Debug)]
#[command(
    name = "garnish",
    version,
    about = "Statistics and figures for scientific results, from Arrow and Polars tables"
)]
struct Cli {
    /// Show debug logs
    #[arg(short, long, global = true)]
    verbose: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    /// What this build can do: version, formats, compute devices, ops
    Doctor,
    /// The built-in ops, or one op's parameters and explainer
    Ops(commands::ops::OpsArgs),
    /// Run any op on a table: `garnish run welch_anova rates.csv value=rate by=condition`
    Run(commands::run::RunArgs),
    /// Run a session saved by the app: its analyses, its views drawn, its pipeline.json
    Session(commands::session::SessionArgs),
    /// Describe a measured column per group: n, mean, SD, SEM, CI, median, quartiles
    Describe(commands::stats::DescribeArgs),
    /// Test whether groups differ (t-tests, ANOVA, rank tests, pairwise)
    Test(commands::stats::TestArgs),
    /// Draw a figure or chart (.json) from a table, as SVG, PDF or PNG
    Plot(commands::plot::PlotArgs),
    /// Serve a folder's tables to garnish's page and to computers (`--web <dist>` serves the page)
    Serve(commands::serve::ServeArgs),
    /// A new one-time pairing code for a folder's `garnish serve`
    ServePair(commands::serve::PairArgs),
    /// Check a running server: pair, read rows, hidden files refused (deploy/smoke-test.sh)
    #[command(hide = true)]
    ServeCheck(commands::serve::CheckArgs),
}

fn main() {
    garnish::init();
    let cli = Cli::parse();
    let level = if cli.verbose { tracing::Level::DEBUG } else { tracing::Level::WARN };
    tracing_subscriber::fmt().with_max_level(level).with_writer(std::io::stderr).init();

    let result = match cli.command {
        Command::Doctor => commands::doctor::run(),
        Command::Ops(args) => commands::ops::run(args),
        Command::Run(args) => commands::run::run(args),
        Command::Session(args) => commands::session::run(args),
        Command::Describe(args) => commands::stats::describe(args),
        Command::Test(args) => commands::stats::test(args),
        Command::Plot(args) => commands::plot::run(args),
        Command::Serve(args) => commands::serve::run(args),
        Command::ServePair(args) => commands::serve::pair(args),
        Command::ServeCheck(args) => commands::serve::check(args),
    };
    let status = match result {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e:#}");
            1
        }
    };
    std::process::exit(status);
}
