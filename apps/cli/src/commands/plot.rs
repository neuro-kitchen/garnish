//! `garnish plot`: a figure or a chart (.json) drawn from a table, as SVG, PDF or PNG.

use std::path::PathBuf;

use anyhow::anyhow;
use clap::Args;
use garnish::io::read_table;
use garnish_plot::{Chart, Figure};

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
    let value: serde_json::Value = serde_json::from_str(&text).map_err(|e| anyhow!("{}: {e}", args.spec.display()))?;
    let table = read_table(&args.input)?;
    // A chart names its kind; a figure has layers
    let svg = if value.get("kind").is_some() {
        let chart: Chart = serde_json::from_value(value).map_err(|e| anyhow!("{}: not a chart: {e}", args.spec.display()))?;
        garnish_plot::gallery::render_svg(&chart, &table)?
    } else {
        let figure: Figure = serde_json::from_value(value).map_err(|e| anyhow!("{}: not a figure: {e}", args.spec.display()))?;
        garnish_plot::render_svg(&figure, &table)?
    };
    garnish_plot::export::write(&svg, &args.output)?;
    println!("{}", args.output.display());
    Ok(())
}
