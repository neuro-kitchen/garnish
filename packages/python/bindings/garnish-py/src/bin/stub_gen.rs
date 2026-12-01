//! Writes the `.pyi` stubs of `garnish._native` into `packages/python/python/garnish/_native/` from
//! the annotated bindings (`#[gen_stub_pyfunction]`). Run after changing a binding:
//!
//! ```text
//! cargo run --profile validate --bin stub_gen
//! ```

fn main() -> Result<(), Box<dyn std::error::Error>> {
    _native::stub_info()?.generate()?;
    Ok(())
}
