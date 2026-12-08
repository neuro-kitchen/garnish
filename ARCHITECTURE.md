# Architecture

garnish has the shape every neuro-kitchen project has (dsp-kitchen's and lucem's). `garnish.toml`
states it as data, and `cargo xtask check-layers` checks it on every pull request: each crate's
place, what it may depend on, its licence, and that no Rust file passes 1000 lines.

## Two tiers

| Tier | Where | What |
|---|---|---|
| Shared infrastructure | [`neuro-kitchen/kitchen`](https://github.com/neuro-kitchen/kitchen) | `kitchen-contract` (ops, types, pipelines as data), `kitchen-scripts`, `kitchen-store`, `kitchen-client` (the runtime), `kitchen-ui` + `kitchen-shell` (widgets, the app's frame), `kitchen-pipeline` (the Pipeline workspace), `kitchen-editor` (the Code workspace); `kitchen-compute` (devices, launches); `kitchen-table` (tables, column summaries, the steps and the engines that run them) |
| The project | this repository | tables, statistics, clustering, figures; garnish's ops, session and runtime; the CLI, the Python package, the desktop app |

A fix to infrastructure is made once, in kitchen. garnish never copies it in: the Pipeline and
Code workspaces are kitchen's (`kitchen-pipeline`, `kitchen-editor`); garnish supplies its ops and
a runner (`apps/desktop/views/src/screens/pipeline/host.rs`).

## Places

```
packages/garnish/lib/        pure libraries: tables, statistics, linear algebra, clustering, figures
packages/garnish/domain/     garnish on kitchen's contract: its data types, formats, ops (pipeline), session
packages/runtime/domain/     garnish on kitchen's runtime: the runner and local runtime, the service screens ask
packages/python/bindings/    the Python extension
apps/cli/                    the `garnish` command
apps/desktop/                the app (kitchen-template's MVVM): runtime → viewmodels (no GPUI) → api
                             (what a plugin sees) → views (GPUI: app/, screens/, ui/) → app (the binary), web
xtask/                       garnish's own tasks
```

A package sees itself and the packages before it (`garnish`, then `runtime`, then `python`); inside one, a part
sees the parts before it (`lib`, then `domain`, then `bindings`). An app sees packages and its own
crates, never another app. `lib` names no `kitchen-*` crate but `kitchen-compute` and `kitchen-table`, and no GPUI;
`domain` and `bindings` no GPUI or kitchen's UI. The view-models never draw; the views never reach
the runtime.

### packages/garnish/lib

| Crate | Owns |
|---|---|
| `garnish-core` | `kitchen-table`'s `Table` re-exported (Arrow columns, each with its role, unit, label), curation (a list of `kitchen_table::Step`), input roles (`input`: what a column input takes), errors, compute (`kitchen-compute`) |
| `garnish-io` | reading and writing tables (CSV, TSV, Parquet, Arrow, JSON, Zarr) |
| `garnish-ops` | statistics on slices, checked against SciPy and statsmodels; `*_table` per group |
| `garnish` | all of the above in one crate |

### packages/garnish/domain

| Crate | Owns |
|---|---|
| `garnish-data` | garnish's port types on `kitchen-contract` (`table`, `figure`, `garnish:stats`, `garnish:fit`) |
| `garnish-formats` | tables as kitchen sources |
| `garnish-pipeline` | every built-in op: its contract, kind and explainer (`catalog/`, a file per family); running it (`exec/`, a file per family); parameters from text (`params`); the guide and its checks (`guide/`); input roles and the plots that show each op (`roles`); the plot catalog (`plots/`: every plot's family, inputs by role, grammar or gallery) and significance brackets from `garnish-ops`' pairwise tests; a table as lienzo's data (`plots::data`) |
| `garnish-session` | the session document (`session.json`): views, analyses, palettes; its version and migrations; curation steps and saved figures; views drawn as figures or charts (`draw`); compiled to a `pipeline.json` (`compile`); the reproduction text |

### packages/runtime/domain

| Crate | Owns |
|---|---|
| `garnish-runtime` | garnish on `kitchen-client`: script ops, the catalog, the runner, a local runtime |
| `garnish-service` | a screen's work, the same in the desktop, `garnish serve` and a page's worker: tables opened, rows on screen, views drawn, figures, tables saved as new files |

Figures are drawn by [lienzo](https://github.com/neuro-kitchen/lienzo), a standalone library (it was
`garnish-plot` until 12-08): the grammar of graphics, gallery charts, SVG, PDF and PNG, from any Arrow
table. It runs no statistics: garnish keeps its plot catalog and runs the tests behind brackets.
`garnish.plot` in Python re-exports `lienzo.plot`.

### Front ends

Every front end runs an op the same way: `garnish_pipeline::execute`, by id, with the op's
parameters.

| Front end | How |
|---|---|
| CLI | `garnish run <op> <table> key=value…`, `garnish session <session.json>`, `garnish ops`, `garnish plot <spec> <table>` (a figure or a chart); `describe` and `test` are shortcuts for ops |
| Python | `garnish.run(op, table, **params)`; `garnish.plot` (ggplot's grammar, and `chart(kind, …)`); `garnish.ops` (SciPy-style functions on arrays) |
| App | through `garnish-runtime` (run records, reuse of identical runs); views drawn by `garnish-session` |
| Web | the same screens; `garnish serve` does the work, or `garnish-engine-web` in a worker on a page alone (Arrow engine, no runs) |
| Pipeline | `garnish-session` compiles a session to kitchen's `Pipeline`, which `kitchen-client` runs |

## Documents

Each document a person or an agent keeps is versioned serde data with a JSON Schema committed in
`docs/public/schemas/`. A test (`json_schemas_are_current`, in `garnish-session`) fails when a
schema is stale; `GARNISH_BLESS=1` rewrites them.

| Document | Type | Version |
|---|---|---|
| `session.json` | `garnish_session::SessionDoc` | `SESSION_VERSION`; older ones read through `migrate` |
| figure | `lienzo::Figure` | `FIGURE_VERSION` |
| chart | `lienzo::Chart` | `CHART_VERSION` |
| `pipeline.json` | `kitchen_contract::Pipeline` | kitchen's `PIPELINE_VERSION` |

## Raw is never touched

Steps (Explore's, a view's, an op's) work on copies in memory. Only an explicit save writes a
derived table, as a new file (`garnish_io::save_new_table`); every other save refuses the raw
table's path (`garnish_io::protect_raw`). Copies the runtime reads go to `.garnish/`.

## Data larger than memory

A file over 512 MB (`GARNISH_MAP_ABOVE_MB`) is opened through `kitchen_table::mapped`, on threads of
its own, into a column file per column in `.garnish/variables`, which the system loads part by part.
The raw file itself is never mapped: another program shortening a mapped file would end the app.

- **Parquet**: opening converts nothing; a column's file is written when the column is first used.
- **CSV, TSV, Arrow**: converted whole when opened; the free disk space is checked first, and a disk
  too small is refused with the space needed.
- **JSON, NDJSON, Zarr**: read in pieces (rows, chunks) into the column files, never whole in memory.
- **Steps** on a mapped table run in batches; their result is a new mapped table in a `step-<hash>`
  folder, reused when the same steps run again. Sorting and filling gaps read one column whole; a
  median per group reads the named columns.
- **Operations** read their columns into memory. `garnish_pipeline::memory` estimates what an
  operation needs and refuses one that will not fit, with the reason; `--anyway` (CLI),
  `GARNISH_RUN_ANYWAY=1` or the app's Table menu runs it anyway.

The folder keeps under 20 GB (`KITCHEN_CACHE_GB`): the least recently used tables go first. Screens
show the first rows.

The raw file's size and date are kept with the table and in `session.json` (`source_state`): the app
and the CLI say when it changed. A Zarr folder is all its files: their names, sizes and dates.

## Code

The Console (kitchen's) tries Python and Rust on the open tables by name. A column is an Arrow file in
`.garnish/variables`, written when first used and memory-mapped by the app, Python, Rust and pipeline
functions alike; code never sees raw. `.garnish/workspace.json` lists the tables and their files.
`send(table, "name")` hands a table to the app; it is kept in `.garnish/made`. A function marked
`@garnish.op` (Rust: `kitchen:` header lines) in `.garnish/ops` is an operation: `garnish-runtime`
runs it in a pipeline, out of process.

A pipeline's Figure node keeps `garnish_session::FigureSettings` in its `view` parameter, edited with
Statistics' settings panel and drawn over the table that reaches it.

## Table steps and engines

Curation is data: a list of `kitchen_table::Step`, run by an `Engine` (`ArrowEngine` everywhere,
`PolarsEngine` on native builds). Both must give the same answer; a kitchen-table test checks it.
In a pipeline the steps are the op `garnish:curate`. Statistics and figures read columns directly
and use no engine.

## Files

One concept per file; a concept of several files is a folder with a thin `mod.rs` that says what
each file holds. `lib.rs` declares modules and re-exports. No file over 1000 lines (the check
fails), and past 500 it warns.

## Tables on screen

The app's screens never hold a table. The runtime opens it and answers with an id; `garnish-service`
then answers calls by that id: rows by range, a view drawn as a scene, checks, a figure, a save.

- Desktop, server and a page's worker run the same `garnish-service`; only the files differ
  (`Files`: a disk, or files picked in the browser).
- View-models queue their calls; the views run them off the UI thread and hand the answers back.
- The desktop opens any file its user picks; a server only what is in its folder.
- Polars and mapped files are off in the browser; kitchen-table's Arrow engine answers there.

## Building

One profile (`validate`) for the build and the tests: `cargo vb` (`cargo xtask build`) and
`cargo vt` (`cargo xtask test`, narrowed by test name after `--`). The desktop GUI and the Python
extension are built by their own steps.

## Left for later

- A DuckDB engine for `kitchen-table`, in its own package; joins through engines.
- Reading only the used columns of a large CSV: it is turned into column files whole, once.
- Operations on data larger than memory in batches (a statistics module shared with dsp-kitchen):
  today an operation reads its columns into memory, and one that will not fit is refused.
- The CLI and Python read tables whole; only the app and pipelines map them.
- A second copy is written of a large table's columns that code uses, when they have missing values or
  hold neither decimal numbers (f64) nor text.
- A page alone runs no pipelines, tests or code: its worker only opens, draws and saves.
