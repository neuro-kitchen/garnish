/// Version, the tables it reads, and the capabilities of this build.
pub fn run() -> anyhow::Result<()> {
    println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
    println!("tables: csv, tsv, parquet, ipc/arrow/feather, json, ndjson/jsonl, zarr");
    println!("statistics: describe, ttest, anova, nonparametric, pairwise, corrections, correlation");
    println!("figures: svg, pdf, png");
    Ok(())
}
