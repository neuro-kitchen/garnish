use garnish::io::Formats;
use garnish::pipeline::run::Registry;

/// Version, the formats it reads, the operations its pipelines run.
pub fn run() -> anyhow::Result<()> {
    println!("{} {}", env!("CARGO_PKG_NAME"), env!("CARGO_PKG_VERSION"));
    let mut formats = Formats::builtin();
    garnish_plot::register_formats(&mut formats);
    println!("formats: {}", formats.names().join(", "));
    let mut registry = Registry::builtin();
    garnish_plot::register_ops(&mut registry);
    println!("operations: {}", registry.names().join(", "));
    Ok(())
}
