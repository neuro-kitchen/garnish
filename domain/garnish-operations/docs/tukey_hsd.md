# Tukey HSD

**Asks** which pairs of group means differ after a significant ANOVA.

## Requirements
- The assumptions of one-way ANOVA (normal, similar variances).

## How it is computed
1. Each pair's difference over the pooled standard error.
2. p from the studentized range distribution, which already allows for every pair.

## Effect size
The difference of means with its simultaneous 95% interval.

## Reference
Tukey (1949); Kramer (1956) for unequal sizes.
