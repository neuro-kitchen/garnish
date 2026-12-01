# Correlation

**Asks** whether two measures move together.

**H₀** no linear (Pearson) or monotonic (Spearman) association. **H₁** there is one.

## Requirements
- Two numeric columns measured on the same rows.
- Pearson: roughly linear, no strong outliers. Spearman: any monotonic relation.

## How it is computed
1. Pearson's r from the covariance over the product of the SDs; t with n − 2 degrees of freedom; Fisher's z for the CI.
2. Spearman's ρ is Pearson's r of the ranks.

## Effect size
r itself (0.1 small, 0.3 medium, 0.5 large); r² the shared variance.

## Next
To predict one from the other: linear regression.

## Reference
Pearson (1895); Spearman (1904).
