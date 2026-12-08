/// Version, the tables it reads, the compute devices and the ops of this build.
pub fn run() -> anyhow::Result<()> {
    println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
    println!("tables: csv, tsv, parquet, ipc/arrow/feather, json, ndjson/jsonl, zarr");
    let devices: Vec<&str> = garnish::core::compute::ComputeTarget::usable().iter().map(|t| t.name()).collect();
    println!("compute: {} (runs on {})", devices.join(", "), super::run::target().name());
    println!("ops: {} built in (garnish ops lists them)", garnish_pipeline::defs().len());
    println!("figures: svg, pdf, png; {} plot kinds", garnish_pipeline::PlotKind::ALL.len());
    Ok(())
}
