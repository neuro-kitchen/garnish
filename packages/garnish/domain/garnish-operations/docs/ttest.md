# t-test, two groups

**Asks** whether two groups' means differ.

**H₀** the two means are equal. **H₁** they differ (or one is larger, one-sided).

## Requirements
- Exactly two independent groups.
- Roughly normal values in each group, or more than about 30 per group.
- Equal variances only for Student's version; Welch's (the default) does not need them.

## How it is computed
1. t = difference of means / its standard error.
2. Welch: each group's own variance, degrees of freedom by Welch–Satterthwaite.
3. Student: pooled variance, n₁ + n₂ − 2 degrees of freedom.
4. The confidence interval of the difference from t's quantile.

## Effect size
Cohen's d: the difference in pooled standard deviations (0.2 small, 0.5 medium, 0.8 large).

## Next
Not normal and small groups: Mann–Whitney U.

## Reference
Welch (1947), *Biometrika* 34:28.
