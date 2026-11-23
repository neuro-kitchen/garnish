//! garnish-ops integration tests, one binary (linked once): each file a module.
//! Run one module: `cargo xtask test -- <module>::`.

mod common;
mod reference;
mod scale;
// xtask new-op: modules are registered above this line
