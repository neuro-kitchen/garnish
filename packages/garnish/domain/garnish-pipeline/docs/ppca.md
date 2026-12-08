# Probabilistic PCA

**Asks** PCA as a model with isotropic noise: components plus a noise variance.

## Requirements
- Numeric columns.

## How it is computed
1. Maximum-likelihood fit (Tipping & Bishop): the top eigenvectors scaled by their excess over the noise.
2. Posterior mean scores for every row.

## Effect size
The noise variance; eigenvalues.

## Reference
Tipping & Bishop (1999), *JRSS B* 61:611.
