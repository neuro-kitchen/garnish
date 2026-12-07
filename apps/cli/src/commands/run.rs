//! `garnish run <op> <table> key=value…`: any built-in op on a table, through
//! `garnish-operations` (the same code the app and a pipeline run).

use std::path::{Path, PathBuf};

use anyhow::{Context as _, anyhow};
use clap::Args;
use garnish::core::Table;
use garnish::core::compute::ComputeTarget;
use garnish::io::{protect_raw, read_table, write_table};
use garnish_operations::{OpOutput, execute, parse_params};

#[derive(Args, Debug)]
pub struct RunArgs {
    /// The op: its id (`garnish:welch_anova`) or its name (`welch_anova`); `garnish ops` lists them
    op: String,
    /// The table (.csv, .tsv, .parquet, …)
    input: PathBuf,
    /// Its parameters, `key=value` (`value=rate by=condition correction=holm`)
    params: Vec<String>,
    /// Write the result here (a table: .csv, .tsv or .parquet; a figure: .svg, .pdf or .png)
    /// instead of printing it
    #[arg(short, long)]
    output: Option<PathBuf>,
    /// Run even when it may not fit in memory
    #[arg(long)]
    anyway: bool,
}

/// `op`'s full id (`welch_anova` → `garnish:welch_anova`).
pub fn op_id(op: &str) -> String {
    if op.contains(':') { op.to_string() } else { format!("garnish:{op}") }
}

/// The compute device: the one the environment names (`GARNISH_BACKEND`), else the first usable
/// one, else the CPU.
pub fn target() -> ComputeTarget {
    ComputeTarget::from_env().unwrap_or(ComputeTarget::Cpu)
}

/// `key=value` pairs, or which one is not.
fn pairs(params: &[String]) -> anyhow::Result<Vec<(String, String)>> {
    params
        .iter()
        .map(|p| {
            p.split_once('=')
                .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
                .ok_or_else(|| anyhow!("`{p}` is not key=value"))
        })
        .collect()
}

/// Runs `op` with `params` (`key=value`) on `table`.
pub fn run_op(op: &str, params: &[(String, String)], table: &Table) -> anyhow::Result<OpOutput> {
    let id = op_id(op);
    let typed = parse_params(&id, params).map_err(|e| anyhow!(e))?;
    execute(&id, &typed, table, target()).map_err(|e| anyhow!(e))
}

/// Prints `out`, or writes it to `output`, which is never the table it came from (`input`).
pub fn finish(out: OpOutput, input: &Path, output: Option<&Path>) -> anyhow::Result<()> {
    if let Some(path) = output {
        protect_raw(input, path)?;
    }
    match (out, output) {
        (OpOutput::Table(t), Some(path)) => {
            write_table(&t, path)?;
            println!("{} rows → {}", t.height(), path.display());
        }
        (OpOutput::Table(t), None) => println!("{}", t.to_polars()?),
        (OpOutput::Figure { svg, .. }, Some(path)) => {
            garnish_plot::export::write(&svg, path)?;
            println!("{}", path.display());
        }
        (OpOutput::Figure { svg, .. }, None) => println!("{svg}"),
    }
    Ok(())
}

pub fn run(args: RunArgs) -> anyhow::Result<()> {
    garnish_operations::memory::run_anyway(args.anyway);
    let table = read_table(&args.input).with_context(|| args.input.display().to_string())?;
    let out = run_op(&args.op, &pairs(&args.params)?, &table)?;
    finish(out, &args.input, args.output.as_deref())
}
