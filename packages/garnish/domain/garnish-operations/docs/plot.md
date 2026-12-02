# Figure

**Asks** draws a figure from a plot spec: a figure (layers of the grammar) or a gallery chart (it names its `kind`).

## Requirements
- A figure's settings (`view`, JSON: the plot, its columns, palette and theme; the app's Figure node writes them), or
- a figure or chart spec (`spec`, JSON) naming the table's columns. A spec wins over settings.

## How it is computed
1. The column steps (JSON), when given, add their columns (PCA, clusters).
2. The settings become a spec.
3. The spec is laid out and written as SVG.
