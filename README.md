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
garnish run welch_anova rates.csv value=rate by=condition      # any op: `garnish ops` lists them
garnish session session.json -o results/                       # a session saved by the app
garnish plot figure.json rates.csv -o rates.pdf                # a figure or a chart
```

```python
import garnish
from garnish.plot import ggplot, aes, geom_bar, geom_errorbar, geom_point, jitter

garnish.ops.ttest_ind([4.1, 5.0, 3.8], [6.2, 5.9, 7.1])           # Welch's, as SciPy's
fig = ggplot(aes(x="condition", y="rate")) + geom_bar() + geom_errorbar() + geom_point(position=jitter(0.2))
fig.save("rates.csv", "rates.pdf")
```

## On the web

```bash
apps/desktop/web/build.sh mt
garnish serve --data results/ --web apps/desktop/web/dist    # shows an address and a one-time code
```

The server does the work; the page gets only the rows on screen and finished plots. A page on its
own (no server) opens files picked in the browser and draws them, but runs no pipelines, tests or
code. In a container: [deploy/README.md](deploy/README.md).

`playground/01_basics/` has the example table, analysis and figure.

## Layout

| Folder | What |
|---|---|
| `packages/garnish/lib/` | the library: `garnish-core` (tables on `kitchen-table`), `garnish-io` (formats), `garnish-ops` (statistics), `garnish` (all of them). Figures come from [lienzo](https://github.com/neuro-kitchen/lienzo) |
| `packages/garnish/domain/` | garnish on kitchen's contract: `garnish-pipeline` (every op), `garnish-session` (`session.json`: views, steps, figures), `garnish-data`, `garnish-formats` |
| `packages/runtime/domain/` | `garnish-runtime`, `garnish-service`: the engine behind the app and `garnish serve` |
| `packages/python/` | the Python package and its extension |
| `apps/cli/`, `apps/desktop/` | the `garnish` command; the app: view-models, views, the desktop binary, the page (`web`) and its worker (`engine-web`) |
| `xtask/` | the one build, the layout check |
| `playground/`, `docs/` | examples, the site (JSON Schemas in `docs/public/schemas/`) |

How the parts depend on each other, and the rules that keep them that way:
[ARCHITECTURE.md](ARCHITECTURE.md). How to build and test: [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

MIT OR Apache-2.0, at your option. Crates under `third_party/` keep their upstream's licence and are
never linked into the others (see [ARCHITECTURE.md](ARCHITECTURE.md#licences)).
