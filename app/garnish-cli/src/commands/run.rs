use std::path::PathBuf;

use clap::Args;
use garnish::io::Formats;
use garnish::pipeline::run::{Registry, run as run_pipeline};

use super::spec::read;

#[derive(Args, Debug)]
pub struct RunArgs {
    /// The pipeline spec (.toml or .json)
    spec: PathBuf,
    /// The input file (any format `garnish` reads)
    input: PathBuf,
    /// The node whose output to write (default: the last one)
    #[arg(long)]
    node: Option<String>,
    /// Where to write the output values (little-endian f32)
    #[arg(short, long)]
    output: PathBuf,
}
/// Reads the whole input, runs the spec, writes one node's output.
pub fn run(args: RunArgs) -> anyhow::Result<()> {
    let spec = read(&args.spec)?;
    let mut formats = Formats::builtin();
    garnish_plot::register_formats(&mut formats);
    let mut source = formats.open(&args.input, None)?;
    let shape = source.shape().clone();
    let values = source.read(0, shape.len())?;

    let mut registry = Registry::builtin();
    garnish_plot::register_ops(&mut registry);
    let mut outputs = run_pipeline(&registry, &spec, values)?;
    let node = match args.node {
        Some(node) => node,
        None => spec.nodes.last().map(|n| n.id.clone()).ok_or_else(|| anyhow::anyhow!("the spec has no nodes"))?,
    };
    let result = outputs.remove(&node).ok_or_else(|| anyhow::anyhow!("no node '{node}' in the spec"))?;
    std::fs::write(&args.output, result.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>())?;
    std::fs::write(format!("{}.json", args.output.display()), serde_json::to_string(&shape)?)?;
    println!("{node}: {} values → {}", result.len(), args.output.display());
    Ok(())
}
