# Changelog

All notable changes, newest first. Versions follow [Semantic Versioning](https://semver.org); in
0.0.x any release may change the API. The crates and the Python package share one version number.

## Unreleased

## [0.0.1] - 2026-12-09

### Changed

- PCA, probabilistic PCA, ICA and clustering come from `kitchen-math`, shared with dsp-kitchen.
  E-Means starts differently there, so its groups may differ from before.
- Docs: the site builds again on Starlight 0.42 (sidebar groups); Get started builds from a clone
  (garnish is not on PyPI) and uses the playground's table; the figure and chart schemas are
  listed; `garnish spec`, which does not exist, is gone.

### Security

- `garnish serve`: a client reaches only the served folder, no hidden file (the server's keys) and
  writes over nothing.

### Added

- **Code on the table** (Explore's Code tab): kitchen's Console on the table shown (Python, Rust,
  SQL), its examples written for the table's columns; an answer opens as a new table (the source
  is never written), an example's plot as a view, and Convert to script opens the steps in the
  Code view. One Console session per project.
- **The browser page reads tables ahead**: helper workers read the picked tables (up to 256 MB) as
  Arrow while the page works (`garnish-table-helper`).

- **The app in a browser**: `garnish serve` (with `serve-pair` for codes), the page, and a page that
  works alone on picked files; a container, a Quadlet and a smoke test.
- **Screens hold table ids, not tables**: rows are asked for as they come on screen (`garnish-service`).
- **Console**: Python and Rust on the open tables by name, columns memory-mapped, the variables list
  (saved in `.garnish/workspace.json`), `send(table, "name")`; `@garnish.op` functions run in pipelines.
- **The Figure node's settings** in the Pipeline's inspector, with a preview.
- **Tables larger than memory**: large CSV, TSV, Parquet, Arrow, JSON, NDJSON and Zarr files are
  memory-mapped; Parquet columns are converted when first used, JSON and Zarr read in pieces, the free
  disk space checked first; curation steps run in batches into new files; the folder of column files
  has a size limit.
- **A memory check before an operation**: one that will not fit is refused with the reason;
  `--anyway` (CLI), `GARNISH_RUN_ANYWAY=1`, or Table > "Run even if memory may run out" in the app.
- **A warning when the raw file changes outside garnish**, while it is open and when a session opens.
- **Shared `kitchen-shell` frame & GPUI figure canvas** (`garnish-viewmodels`, `garnish-views`,
  `garnish-app`): adopted the `knowledge/app-design` Paprika palette (`Palette::PAPRIKA`), full
  `kitchen_shell::Shell` frame (`Data`, `Statistics`, `Figures`, `Analyses`, plus shared `Pipeline`
  and `Code` workspaces, `File → Open…` picker for all table formats, `Ctrl+K` command search, and
  status meters), start homepage with 3 live vector example cards (`Firing rates`, `Dose response`,
  `Before / after`) and live "This computer" diagnostics, and a GPU vector canvas renderer for
  `garnish_plot::scene::Scene`.
- **Additional table formats** (`garnish-io`, `garnish-formats`): added Arrow IPC / Feather
  (`.ipc`, `.arrow`, `.feather`), JSON (`.json`), NDJSON (`.ndjson`, `.jsonl`), and columnar Zarr
  v2/v3 groups (`.zarr`) with full `<table>.columns.json` metadata sidecar support (JSON/NDJSON
  implemented via `serde_json` to avoid unpublished `polars-json 0.55.2`).
- **Python bindings** (`garnish-py-core`, `garnish`): exposed new statistics (`shapiro`,
  `ks_1samp_normal`, `ks_2samp`, `mannwhitneyu_exact`, `wilcoxon_exact`, `tukey_hsd`, `dunn`,
  `poly_fit`, `kaplan_meier`, `log_rank`), GPU/CPU `pca`, `kmeans`, and `hdbscan`, `@garnish.op`
  / `@garnish.param` script-op decorators, and `garnish.plot` violins, facets, brackets, and
  journal themes.
- **MVVM desktop app (`kitchen v0.0.11` / `gpui-kit 0.11`)** (`garnish-viewmodels`,
  `garnish-views`, `garnish-app`): headless-testable `AppViewModel` talking exclusively to
  `kitchen-client::Runtime`, GPUI `GarnishWindow` + figure scene view on `kitchen-ui`, and strict
  `viewmodels`/`views` layer isolation enforced by `kitchen.toml`.
- **Domain & kitchen runtime (`v0.0.11`)** (`garnish-model`, `garnish-formats`,
  `garnish-operations`, `garnish-runtime`): wired garnish's types, ops, `.garnish/ops` scripts,
  and `.garnish/` content-addressed store onto `kitchen-contract`, `kitchen-scripts`,
  `kitchen-store`, and `kitchen-client::Local`.
- **Extended figures** (`garnish-plot`): violin plots (`Geom::Violin` + `Stat::Density` Gaussian
  KDE), multi-panel facets (`facet_wrap`, `facet_grid`), significance brackets (`Bracket`, `stars`),
  and journal publication themes (`Nature`, `Science`, `Cell`, `Minimal`).
- **Extended statistics** (`garnish-ops`): Tukey's HSD (studentized range quadrature) and Dunn's
  post-hoc tests, exact small-sample Mann–Whitney U and Wilcoxon signed-rank tests, normality tests
  (Shapiro–Wilk, 1-sample and 2-sample Kolmogorov–Smirnov), two-way and repeated-measures ANOVA
  (with Greenhouse–Geisser ε), curve fitting (polynomial + Levenberg–Marquardt nonlinear models),
  and survival analysis (Kaplan–Meier with Greenwood SE / log-log CI and Mantel–Haenszel log-rank).
- **Compute layer** (`garnish-core`): integrated `kitchen-compute` (`v0.0.1`) with `compute`,
  `wgpu`, `cpu`, `cuda`, and `hip` feature flags and `GARNISH` env prefix setup in `init()`.
- **Linear algebra & dimensionality reduction** (`garnish-linalg`): device-resident CubeCL
  `matmul`, `covariance`, `symmetric_eigen`, `cholesky`, `PcaModel`, `TopComponents`, `PpcaModel`,
  `FastIcaModel`, and `DeviceProjection` (ported from `dsp-kitchen`).
- **Clustering & density estimation** (`garnish-cluster`): device-resident CubeCL `kmeans`,
  `emeans`, `hdbscan`, `gmm` (with BIC selection), `bipartite` (Louvain + k-NN), `density_peaks`,
  `kde_merge`, `DevicePoints`, and `subsample` (ported from `dsp-kitchen`).
- Project created from [kitchen-template](https://github.com/neuro-kitchen/kitchen-template) 0.2.0.
- **Tables** (`garnish-core`, `garnish-io`): Polars data frames with column roles, units and labels;
  CSV, TSV and Parquet, the columns' metadata in a sidecar.
- **Statistics** (`garnish-ops`): descriptive statistics per group; t-tests (one sample, Student,
  Welch, paired) with intervals and Cohen's d; one-way ANOVA (η²); Mann–Whitney, Wilcoxon and
  Kruskal–Wallis (normal / χ² approximations with tie corrections); Bonferroni, Holm, Šidák and
  Benjamini–Hochberg corrections; pairwise comparisons; Pearson and Spearman correlation; linear
  regression. Each checked against SciPy and statsmodels on fixed data.
- **Analyses** (`garnish-pipeline`): steps over tables as a versioned spec (describe, ttest,
  paired_ttest, anova, mann_whitney, wilcoxon, kruskal_wallis, pairwise, correlation, regression).
- **Figures** (`garnish-plot`): a grammar of graphics (ggplot's idioms) with summary, bin and box
  stats, dodge and seeded jitter, linear and log scales, light and dark themes on the Okabe–Ito
  palette; SVG with the spec inside, PDF and PNG in pure Rust; every layer's data as a table.
- **Command line**: `describe`, `test`, `plot`, `run`.
- **Python**: `garnish.ops` in SciPy's names; `garnish.plot` in plotnine's style, drawn in Rust,
  shown in Jupyter and marimo.

### Changed

- **Cleaned workspace tree for the new kitchen/kitchen-compute standard** (decision 0018, amended):
  moved pure library crates (`garnish`, `garnish-core`, `garnish-io`, `garnish-ops`, `garnish-plot`)
  into `lib/`, removed pre-standard boilerplate crates (`serve/`, `hub/`, `engine/`, `plugins/`,
  `app/garnish-mcp`, `app/garnish-app*`), updated `Cargo.toml` to `resolver = "3"`, and added
  per-layer `forbid`/`allow` checks in `kitchen.toml` + `xtask`.

### Not yet

- Tukey's and Dunn's post hoc tests, exact small-sample rank tests, normality tests, two-way and
  repeated-measures ANOVA, curve fitting, survival; violins, facets and significance brackets;
  the interactive (GPUI) figure view; wiring `domain/` and `app/` onto `kitchen` (`kitchen-contract`,
  `kitchen-engine`, `kitchen-store`, `kitchen-client`, `kitchen-shell`) and `kitchen-compute`.
