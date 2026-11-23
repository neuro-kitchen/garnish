use garnish::pipeline::run::Registry;

/// Version, the tables it reads, the operations its analyses run.
pub fn run() -> anyhow::Result<()> {
    println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
    println!("tables: csv, tsv, parquet");
    let mut registry = Registry::builtin();
    garnish_plot::register_ops(&mut registry);
    println!("operations: {}", registry.names().join(", "));
    Ok(())
}
