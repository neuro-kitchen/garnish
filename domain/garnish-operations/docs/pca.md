# PCA

**Asks** a few directions that keep most of the variation in many numeric columns.

## Requirements
- Numeric columns; standardise when they are on different scales (the switch).

## How it is computed
1. Centre the columns; covariance matrix; its eigenvectors (GPU or CPU) are the components.
2. Each row's scores on the first components.

## Effect size
Explained variance ratio of each component.

## Next
Cluster the scores, or colour a scatter of PC1 against PC2.

## Reference
Pearson (1901); Hotelling (1933).
