# garnish

Statistics and figures for scientific results, from Arrow and Polars tables: the last step of a
neuro-kitchen chain, where results become numbers and figures. One engine behind a Rust library, a
Python package, a command line, a desktop app, a browser viewer and tools for agents (MCP).

- **Statistics**, each checked against SciPy and statsmodels: descriptive statistics per group,
  t-tests (Student, Welch, paired), one-way ANOVA, Mann–Whitney, Wilcoxon, Kruskal–Wallis,
  pairwise comparisons with Holm / Bonferroni / Šidák / FDR corrections, Pearson and Spearman
  correlation, linear regression.
- **Figures** in ggplot's grammar (points, lines, bars, error bars, box plots, histograms; summary,
  bin and box stats; dodge and seeded jitter), Okabe–Ito colours, drawn in pure Rust to SVG, PDF
  and PNG. A figure is data: its spec travels inside the SVG, and every layer's numbers can be
  extracted as a table.
- **Analyses** as data: steps over tables in a versioned spec, run the same from the CLI, Python,
  the app or an agent.

```bash
garnish describe rates.csv --value rate --by condition
garnish test rates.csv --value rate --by condition --test pairwise --correction holm
garnish run analysis.toml rates.csv -o results/
garnish plot figure.json rates.csv -o rates.pdf
```

```python
import garnish
from garnish.plot import ggplot, aes, geom_bar, geom_errorbar, geom_point, jitter

garnish.ops.ttest_ind([4.1, 5.0, 3.8], [6.2, 5.9, 7.1])           # Welch's, as SciPy's
fig = ggplot(aes(x="condition", y="rate")) + geom_bar() + geom_errorbar() + geom_point(position=jitter(0.2))
fig.save("rates.csv", "rates.pdf")
```

`playground/01_basics/` has the example table, analysis and figure.

## Layout

| Folder | What |
|---|---|
| `crates/` | the library: `garnish-core` (tables, errors; the one crate naming Polars), `garnish-ops` (statistics), `garnish-io` (CSV, TSV, Parquet), `garnish` (all of them) |
| `engine/` | analyses (steps over tables), the session document, the engine in a browser worker |
| `plot/` | the domain: figures (`garnish-plot`) |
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
