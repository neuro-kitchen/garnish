use std::path::PathBuf;

use clap::Args;
use garnish::pipeline::PipelineSpec;

#[derive(Args, Debug)]
pub struct SpecArgs {
    /// The spec to check (.toml or .json)
    path: Option<PathBuf>,
    /// Print the spec format's JSON Schema instead
    #[arg(long, conflicts_with = "path")]
    schema: bool,
}

pub fn run(args: SpecArgs) -> anyhow::Result<()> {
    if args.schema {
        println!("{}", serde_json::to_string_pretty(&garnish::pipeline::spec_schema())?);
        return Ok(());
    }
    let path = args.path.ok_or_else(|| anyhow::anyhow!("a spec to check, or --schema"))?;
    let spec = read(&path)?;
    let order = spec.order()?;
    println!(
        "{}: {} nodes, in order: {}",
        path.display(),
        order.len(),
        order.iter().map(|n| n.id.as_str()).collect::<Vec<_>>().join(" → ")
    );
    Ok(())
}

/// A spec from a .toml or .json file.
pub fn read(path: &std::path::Path) -> anyhow::Result<PipelineSpec> {
    let text = std::fs::read_to_string(path).map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
    Ok(match path.extension().and_then(|e| e.to_str()) {
        Some("json") => serde_json::from_str(&text)?,
        _ => toml::from_str(&text)?,
    })
}
