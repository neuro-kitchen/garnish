//! One module per command, each with its own arguments.

pub mod doctor;
pub mod plot;
pub mod run;
pub mod session;
pub mod spec;
pub mod stats;

/// `garnish mcp`: the agents' tools over stdio until the client goes away.
pub fn mcp() -> anyhow::Result<()> {
    let runtime = tokio::runtime::Runtime::new()?;
    runtime.block_on(garnish_mcp::serve_stdio()).map_err(anyhow::Error::msg)
}
