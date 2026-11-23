use std::path::PathBuf;

use clap::Args;
use garnish::io::{read_table, write_table};
use garnish::pipeline::run::{Registry, run as run_pipeline};

use super::spec::read;

#[derive(Args, Debug)]
pub struct RunArgs {
    /// The analysis (.toml or .json)
    spec: PathBuf,
    /// The table to analyse (.csv, .tsv or .parquet)
    input: PathBuf,
    /// The folder the results go to: one table per node, named by its id
    #[arg(short, long)]
    output: PathBuf,
    /// The results' format
    #[arg(long, default_value = "csv", value_parser = ["csv", "tsv", "parquet"])]
    format: String,
    /// Only this node's result
    #[arg(long)]
    node: Option<String>,
}

/// Reads the table, runs the analysis, writes each node's result table.
pub fn run(args: RunArgs) -> anyhow::Result<()> {
    let spec = read(&args.spec)?;
    let table = read_table(&args.input)?;
    let mut registry = Registry::builtin();
    garnish_plot::register_ops(&mut registry);
    let results = run_pipeline(&registry, &spec, table)?;
    std::fs::create_dir_all(&args.output)?;
    for (id, result) in &results {
        if args.node.as_deref().is_some_and(|only| only != id) {
            continue;
        }
        let path = args.output.join(format!("{id}.{}", args.format));
        write_table(result, &path)?;
        println!("{id}: {} rows → {}", result.height(), path.display());
    }
    if let Some(only) = &args.node {
        anyhow::ensure!(results.contains_key(only), "no node '{only}' in the analysis");
    }
    Ok(())
}
