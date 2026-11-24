//! `garnish`: a thin command line over the library. Each command lives in its own module with its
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
    /// What this build can do: version, formats, operations
    Doctor,
    /// Describe a measured column per group: n, mean, SD, SEM, CI, median, quartiles
    Describe(commands::stats::DescribeArgs),
    /// Test whether groups differ (t-tests, ANOVA, rank tests, pairwise)
    Test(commands::stats::TestArgs),
    /// Draw a figure (.json) from a table, as SVG, PDF or PNG
    Plot(commands::plot::PlotArgs),
    /// Run an analysis (.toml or .json) over a table, writing each step's result table
    Run(commands::run::RunArgs),
    /// Check a pipeline spec, or print its JSON Schema
    Spec(commands::spec::SpecArgs),
    /// Create, show or change a session document
    Session(commands::session::SessionArgs),
    /// Serve the agents' tools (Model Context Protocol) over stdin/stdout
    Mcp,
}

fn main() {
    garnish::init();
    let cli = Cli::parse();
    let level = if cli.verbose { tracing::Level::DEBUG } else { tracing::Level::WARN };
    tracing_subscriber::fmt().with_max_level(level).with_writer(std::io::stderr).init();

    let result = match cli.command {
        Command::Doctor => commands::doctor::run(),
        Command::Describe(args) => commands::stats::describe(args),
        Command::Test(args) => commands::stats::test(args),
        Command::Plot(args) => commands::plot::run(args),
        Command::Run(args) => commands::run::run(args),
        Command::Spec(args) => commands::spec::run(args),
        Command::Session(args) => commands::session::run(args),
        Command::Mcp => commands::mcp(),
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
