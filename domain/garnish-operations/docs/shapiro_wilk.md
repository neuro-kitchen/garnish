# Shapiro–Wilk

**Asks** whether a measure (or each group) could come from a normal distribution.

**H₀** the values are normally distributed. **H₁** they are not.

## Requirements
- 3 to 5000 values per group.
- Independent observations.

## How it is computed
1. Sort the values; weight them by the expected normal order statistics (Royston's approximation).
2. W is the squared correlation between the sorted values and those weights.
3. p from Royston's (1995) normalising transform of W.

## Effect size
W close to 1 means close to normal.

## Next
p ≥ .05 in every group: a parametric test (t, ANOVA) fits; otherwise a rank test (Mann–Whitney, Kruskal–Wallis).

## Reference
Shapiro & Wilk (1965); Royston (1995), *Appl. Stat.* 44:547.
