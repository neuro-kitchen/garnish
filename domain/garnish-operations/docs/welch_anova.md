# Welch's ANOVA

**Asks** whether the means of two or more groups differ when their variances may not be equal.

**H₀** all group means are equal. **H₁** at least one differs.

## Requirements
- Independent groups, at least two values each.
- Roughly normal values within each group. Equal variances are not needed.

## How it is computed
1. Weight each group by nᵢ / sᵢ².
2. Compare the means around their weighted mean, corrected by Welch's factor.
3. F with k − 1 and a fractional second degrees of freedom.

## Effect size
η² from the ordinary sums of squares.

## Next
A significant F: pairwise Welch t-tests with Holm's correction (or Games–Howell).

## Reference
Welch (1951), *Biometrika* 38:330.
