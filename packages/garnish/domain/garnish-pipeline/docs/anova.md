# One-way ANOVA

**Asks** whether the means of two or more groups differ.

**H₀** all group means are equal. **H₁** at least one differs.

## Requirements
- Independent groups.
- Roughly normal values within each group.
- Similar variances (largest SD less than about 1.5× the smallest); otherwise Welch's ANOVA.

## How it is computed
1. Between-groups sum of squares: Σ nᵢ (meanᵢ − grand mean)².
2. Within-groups: Σ Σ (x − meanᵢ)².
3. F = (between / (k − 1)) / (within / (N − k)); p from the F distribution.

## Effect size
η² = between / total: the share of the variance the groups explain (0.01 small, 0.06 medium, 0.14 large).

## Next
A significant F: Tukey HSD for the pairs.

## Reference
Fisher (1925), *Statistical Methods for Research Workers*.
