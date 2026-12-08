//! `garnish plot`: a figure or a chart (.json) drawn from a table, as SVG, PDF or PNG.

use std::path::PathBuf;

use anyhow::anyhow;
use clap::Args;
use garnish::io::{protect_raw, read_table};
use lienzo::Drawing;

#[derive(Args, Debug)]
pub struct PlotArgs {
    /// The spec (.json): a garnish figure (layers of the grammar) or a chart (`"kind": "sankey"`, …)
    spec: PathBuf,
    /// The table it draws (.csv, .tsv or .parquet)
    input: PathBuf,
    /// The file to write: .svg, .pdf or .png
    #[arg(short, long)]
    output: PathBuf,
}

pub fn run(args: PlotArgs) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(&args.spec).map_err(|e| anyhow!("{}: {e}", args.spec.display()))?;
    let drawing = Drawing::from_json(&text).map_err(|e| anyhow!("{}: {e}", args.spec.display()))?;
    let svg = drawing.svg(&garnish_pipeline::plots::data(&read_table(&args.input)?)?)?;
    protect_raw(&args.input, &args.output)?;
    lienzo::export::write(&svg, &args.output)?;
    println!("{}", args.output.display());
    Ok(())
}
