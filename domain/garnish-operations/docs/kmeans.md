# k-means

**Asks** k groups of rows whose values are close (round clusters of similar size).

## Requirements
- Numeric columns, no missing values in the rows used (others get no cluster).
- Standardise columns on different scales (the switch).

## How it is computed
1. k-means++ seeding, then Lloyd's iterations on the GPU (or CPU) until the centres stop moving.
2. Several starts; the one with the lowest inertia is kept.

## Effect size
Inertia (within-cluster sum of squares).

## Next
Clusters of very different size or shape: GMM or HDBSCAN.

## Reference
Lloyd (1982); Arthur & Vassilvitskii (2007).
