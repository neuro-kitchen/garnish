# garnish

Statistics and figures for scientific results, from Arrow and Polars tables.
One engine behind a Rust library, a Python package, a command line, a desktop app, a browser viewer
and tools for agents (MCP).

```bash
pip install garnish            # Python
cargo add garnish              # Rust
garnish doctor                 # what this build can do: formats, operations
```

```python
import garnish
print(garnish.ops.scale([1.0, 2.0], factor=2.0))
```

## Layout

| Folder | What |
|---|---|
| `crates/` | the library: `garnish-core` (types, errors, compute), `garnish-ops` (kernels), `garnish-io` (formats), `garnish` (all of them) |
| `engine/` | the pipeline engine, the session document, the engine in a browser worker |
| `plot/` | the domain |
| `third_party/` | upstream code under its own licence, one crate per upstream |
| `hub/`, `serve/` | downloads; network sessions and views |
| `app/` | the command line, MCP tools, the desktop app, the app in a browser |
| `plugins/` | the domain inside the app; separate programs the CLI runs |
| `bindings/python/` | the Python package |
| `playground/`, `benchmarks/`, `docs/`, `deploy/` | examples, timings, the site, the server container |

How the parts depend on each other, and the rules that keep them that way:
[ARCHITECTURE.md](ARCHITECTURE.md). How to build and test: [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

MIT OR Apache-2.0, at your option. Crates under `third_party/` keep their upstream's licence and are
never linked into the others (see [ARCHITECTURE.md](ARCHITECTURE.md#licences)).
