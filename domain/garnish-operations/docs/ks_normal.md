# Kolmogorov–Smirnov, against a normal

**Asks** whether a measure follows a normal distribution (fitted or given).

**H₀** the values come from the normal distribution. **H₁** they do not.

## Requirements
- Independent observations.
- Continuous values (ties weaken it).

## How it is computed
1. Fit the normal's mean and SD (or take the given ones).
2. D is the largest gap between the empirical and the normal cumulative distribution.
3. p from the Kolmogorov distribution.

## Next
Prefer Shapiro–Wilk for small samples; KS has less power there.

## Reference
Massey (1951), *JASA* 46:68.
