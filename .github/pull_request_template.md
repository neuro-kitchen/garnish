## What and why

<!-- What this changes and why; link the issue it closes (Closes #…). -->

## Checks

- [ ] `cargo xtask check-layers`: every crate in its place (garnish.toml)
- [ ] `cargo xtask test`: the one build
- [ ] Python tests, if the bindings or the operations they call changed: `maturin develop --profile validate`, then `pytest packages/python/tests`
- [ ] Results checked against their reference where they can change
- [ ] Session document or pipeline spec changed: `SCHEMA_VERSION` bumped and a migration added (`engine/garnish-session/src/migrate.rs`)
- [ ] Docs and the CHANGELOG updated if behaviour or API changed

## Licences

- [ ] No MIT / Apache-licensed crate gains a dependency on a crate under another licence (garnish.toml `[project.licenses]`); code ported from elsewhere keeps its upstream notice (see CONTRIBUTING.md)
