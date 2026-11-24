# Architecture

Every neuro-kitchen project has the same shape. This shape comes from what dsp-kitchen and lucem
learned building the same kind of tool twice. This file explains the shape. `kitchen.toml` states
it as data, and `cargo xtask check-layers` checks it on every pull request.

## In garnish

- **Tables are the base data.** `garnish-core::Table` is a Polars data frame plus each column's role
  (measure, group, id), unit and label. Statistics and figures read it through plain accessors
  (`values`, `labels`, `groups`), so only `table.rs` follows Polars' API, and `garnish-core` is the
  one crate allowed to name Polars (kitchen.toml), until kitchen-table takes that role.
- **Statistics work on slices** (`&[f64]`) and are checked against SciPy and statsmodels
  (`crates/garnish-ops/tests/fixtures`); the `*_table` functions apply them per group.
- **A figure is data** (`garnish-plot::spec`), built in ggplot's grammar. Its statistics are
  `garnish-ops`' own, so a figure's error bars and the analysis' table agree. Every layer's computed
  data comes back as a table, and the spec travels inside the SVG.
- **Rendering is a scene** (shapes in pixels) that SVG draws now, from which PDF and PNG are made in
  pure Rust (svg2pdf, resvg), and that GPUI will draw for the interactive view.

## Two tiers

| Tier | Where | What |
|---|---|---|
| Shared infrastructure | [`neuro-kitchen/kitchen`](https://github.com/neuro-kitchen/kitchen), published crates | `kitchen-ui` + `kitchen-shell` (the app's widgets and frame), `kitchen-hub` (verified downloads), `kitchen-compute` (runtime choice, device lifetime, launch geometry, autotune: branch `feat/compute`), `kitchen-net` (a server's certificate authority, pairing, TLS for QUIC: branch `feat/network`); planned: `kitchen-table` (Polars) |
| The project | this repository | the data type, its kernels and formats, the pipeline and session document, the domain, the screens |

A fix to infrastructure is made once, in kitchen, and every project picks it up with a version
bump. A project never copies infrastructure code in. If it needs something kitchen lacks, add it
to kitchen.

## Layers

Lowest first. A crate depends only on crates in its own layer or below.

```
tools          xtask, garnish-benchmarks
frontends      garnish-cli  garnish-app  garnish-app-web  garnish-py (+ garnish-py-core, garnish-py-plot)
plugins        garnish-app-plot
frontend-core  garnish-app-core  garnish-mcp  garnish-engine-web
serve          garnish-stream
facade         garnish
domain         garnish-plot
engine         garnish-pipeline  garnish-session  garnish-view
library        garnish-ops  garnish-io  garnish-hub
core           garnish-core
```

### What each layer owns

- **core**: the project's base data type, its shape and units, and its error type. It provides
  `init()`. **No domain concepts here.**
  In dsp-kitchen, recordings, time and channel masks grew into `dspk-core`. They belong in the
  domain crate, or in `garnish-io` if they're a format concern.
- **library**: operations (`garnish-ops`), formats (`garnish-io`) and the catalog of downloadable
  artifacts (`garnish-hub`).
- **engine**: the pipeline (a graph of ops as data, run on any target), the **session document**
  (what the app, the CLI and an agent all read and edit), and views (pyramids or envelopes for
  display).
- **domain**: what makes this project more than generic processing. It's built on the layers
  below, and front ends reach it through plugins and registration points. Front ends never reach
  into it directly.
- **facade**: `garnish` re-exports the library for users (`garnish::ops::…`).
- **serve**: network sessions. Who may connect (authority, pairing, TLS) is `kitchen-net`'s; the
  project's messages live
  here.
- **frontend-core**: `garnish-app-core` is the app **without a domain**. It defines `AppPlugin`,
  and the domain arrives as a plugin (`plugins/app/garnish-app-plot`). dsp-kitchen works this
  way; lucem's app-core depended on its domain crate directly, which is what this rule prevents.
  `garnish-mcp` holds the agents' tools over the session document.
- **frontends**: programs and extension modules. Each one calls `garnish_core::init()` first,
  registers its plugins, and holds no logic of its own beyond argument parsing and presentation.

### Folders are not layers

Folders group crates by what they are: `serve/` holds both the stream and the view crate, and
`third_party/` holds every upstream crate. Layers are what may depend on what. `kitchen.toml`
holds both mappings.

## Rules (checked)

`cargo xtask check-layers` fails on any of these:

1. **Every crate is placed.** A new crate goes into a layer in `kitchen.toml`, or under
   `[rules] isolated`.
2. **No upward dependencies.** Dev-dependencies are exempt, so a test may drive the pipeline.
3. **No forbidden dependencies.** Polars only comes in through `kitchen-table`, so the whole
   workspace has one feature set and one version.
4. **Isolated licences.** A crate under another licence (`third_party/`) may only be a dependency
   of the crates listed for it, which are separate programs that front ends run and never link.
   Every other crate carries the project licence.

`deny.toml` adds:
- no crate with a known vulnerability
- only allowed licences
- crates.io as the only source
- one `gpui-kit` and one `wgpu` in the build

## Contracts

Three documents outlive the code that writes them: **the session document**, **the pipeline
spec** and **the wire protocol**. Old files must keep opening. Each of them has:

- a `SCHEMA_VERSION` constant, written into every file;
- a `migrate.rs` that brings any older version up to the current one, one step at a time, with a
  test per step on a fixture of the old version;
- a JSON Schema generated from the types (`schemars`) and committed under `docs/public/schemas/`.
  A test fails when the committed schema is stale, so a change to the format is always visible in
  review.

## Conventions

These are the lessons both projects learned:
- **One build.** Everything uses `--profile validate`. Build and test only through
  `cargo xtask build` / `cargo xtask test`. Narrow tests by name (`cargo xtask test -- <module>::`),
  never with `-p`: a package subset resolves features differently and rebuilds.
- **Every operation is tested against a reference:** a direct computation, or SciPy's /
  statsmodels' results kept as fixtures. `cargo xtask new-op <name>` lays out an operation and its
  test.
- **One concept per module.**
- **Every tunable value is a setting with a visible default:** a config field, or a Python keyword
  with its default in the signature. Never a constant buried in a function.
- **Commit messages:** `type(scope): summary` (`feat`, `fix`, `perf`, `docs`, `test`, `ci`,
  `refactor`, `chore`). The body says what changed and how it was checked.

## Licences

The project is MIT OR Apache-2.0. Upstream code ported into the project lives in
`third_party/<upstream>` under that upstream's licence:

- One crate per upstream project, even if that means a copy.
- The module docs and the crate's `NOTICE.md` name the source (file, version).
- A GPL crate is reached only through a separate program in `plugins/cli/`. The front ends run it
  as a process and never link it. `cargo tree -i <crate>` must show only that program, and
  `check-layers` enforces this.
