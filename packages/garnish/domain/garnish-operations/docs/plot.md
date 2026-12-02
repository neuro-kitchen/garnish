# Figure

**Asks** draws a figure from a plot spec: a figure (layers of the grammar) or a gallery chart (it names its `kind`).

## Requirements
- A figure or chart spec (JSON) naming the table's columns.

## How it is computed
1. The column steps (JSON), when given, add their columns (PCA, clusters).
2. The spec is laid out and written as SVG.
