# E-Means

**Asks** k groups like k-means, fitted by stochastic mini-batch epochs (fast on large tables), with cluster revival.

## Requirements
- Numeric columns; large tables are where it pays.

## How it is computed
1. Mini-batch updates over shuffled epochs; batch size and step follow the batch law.
2. Dead clusters are revived by splitting the largest.

## Effect size
Inertia, as k-means.

## Reference
garnish's implementation (see garnish-cluster docs).
