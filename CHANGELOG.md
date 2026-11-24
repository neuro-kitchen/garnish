# Changelog

All notable changes, newest first. Versions follow [Semantic Versioning](https://semver.org); in
0.0.x any release may change the API. The crates and the Python package share one version number.

## Unreleased

### Added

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

### Not yet

- Tukey's and Dunn's post hoc tests, exact small-sample rank tests, normality tests, two-way and
  repeated-measures ANOVA, curve fitting, survival; violins, facets and significance brackets;
  the interactive (GPUI) figure view; reading `kitchen-artifacts` provenance with the tables.
- Nothing is built or tested yet: v0.0.1 was written without a build step.
