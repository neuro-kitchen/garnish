# KDE merge

**Asks** an over-clustering (k-means) merged where two clusters are not separated by a dip in density.

## Requirements
- Numeric columns.

## How it is computed
1. k-means with initial_k clusters.
2. Each neighbouring pair projected on its axis; a kernel density dip test decides whether to merge.
3. Small clusters join their nearest.

## Reference
garnish-cluster (after Hartigan's dip test).
