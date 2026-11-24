//! `garnish plot`: a figure (.json) drawn from a table, as SVG, PDF or PNG.

use std::path::PathBuf;

use clap::Args;
use garnish::io::read_table;
use garnish_plot::{Figure, render_svg};

#[derive(Args, Debug)]
pub struct PlotArgs {
    /// The figure (.json: a garnish figure spec)
    figure: PathBuf,
    /// The table it draws (.csv, .tsv or .parquet)
    input: PathBuf,
    /// The file to write: .svg, .pdf or .png
    #[arg(short, long)]
    output: PathBuf,
}

pub fn run(args: PlotArgs) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(&args.figure).map_err(|e| anyhow::anyhow!("{}: {e}", args.figure.display()))?;
    let figure: Figure = serde_json::from_str(&text).map_err(|e| anyhow::anyhow!("{}: {e}", args.figure.display()))?;
    let table = read_table(&args.input)?;
    let svg = render_svg(&figure, &table)?;
    garnish_plot::export::write(&svg, &args.output)?;
    println!("{}", args.output.display());
    Ok(())
}
