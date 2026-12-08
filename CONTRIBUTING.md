# Contributing to garnish

Thanks for helping. Issues are welcome for bugs, for results that differ from their reference, and
for features (the forms ask for what we need to reproduce). For a security problem, see
[SECURITY.md](SECURITY.md) instead.

## Setup

```bash
git clone https://github.com/neuro-kitchen/lienzo        # figures, a sibling checkout
git clone https://github.com/neuro-kitchen/garnish && cd garnish
uv sync                                   # Python: builds and installs packages/python (editable) and ../lienzo
cargo xtask build                         # every crate, --profile validate
```

## One build

`cargo xtask build` and `cargo xtask test` (short forms: `cargo vb`, `cargo vt`) always use the
same profile and features. Any other combination recompiles the dependencies from scratch. So:

- **Narrow tests by name:** `cargo xtask test -- view:: budget::`. Never use `-p`, which takes
  other features and rebuilds.

## Tests

- Every operation is tested against a reference: a direct computation, or SciPy's / statsmodels'
  results kept as fixtures.
- A new operation: `cargo xtask new-op <name>` writes the operation and its test, and registers
  them.

## Code

- Follow [ARCHITECTURE.md](ARCHITECTURE.md): layers, contracts, conventions.
  `cargo xtask check-layers` must pass.
- Match the surrounding code: naming, comment density, module layout.
- Commit messages: `type(scope): summary`. The body says what changed and how it was checked.

## Working on kitchen at the same time

The shared crates (`kitchen-ui`, `kitchen-shell`) come from crates.io. To use
a local kitchen checkout, put a `.cargo/config.toml` in the folder that holds both checkouts.
Cargo reads it from parent folders, so this repository's own committed config stays untouched:

```toml
[patch.crates-io]
kitchen-ui = { path = "kitchen/crates/kitchen-ui" }
kitchen-shell = { path = "kitchen/crates/kitchen-shell" }
```

## Licences

garnish is MIT OR Apache-2.0. Code ported from another project lives in `third_party/` under its
upstream's licence (see [ARCHITECTURE.md](ARCHITECTURE.md#licences)). By contributing, you agree
that your contribution is licensed the same way as the code it changes.
