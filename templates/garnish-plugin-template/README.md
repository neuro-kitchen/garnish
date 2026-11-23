# A garnish plugin, outside this repository

For people who extend garnish without changing it: their own operations (Rust or Python) and
recipes, loaded by the app and the command line. Copy this folder to start one.

- `garnish-plugin.toml`: the plugin's name, version, and what it provides.
- `ops/`: operations, one file each.
- `recipes/`: pipeline specs that use them (`schema_version` as in `docs/public/schemas/pipeline.schema.json`).
