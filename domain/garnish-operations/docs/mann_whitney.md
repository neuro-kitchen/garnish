# Mann–Whitney U

**Asks** whether values in one group tend to be larger than in the other (ranks, no normality needed).

**H₀** neither group tends to have larger values. **H₁** one does.

## Requirements
- Exactly two independent groups.
- Ordinal or continuous values; similar shapes if read as a difference of medians.

## How it is computed
1. Rank all values together (ties get the average rank).
2. U from the rank sum of the first group.
3. p by the normal approximation with a tie correction, or exactly for small groups without ties.

## Effect size
Rank-biserial r = 1 − 2U / (n₁n₂).

## Reference
Mann & Whitney (1947), *Ann. Math. Stat.* 18:50.
