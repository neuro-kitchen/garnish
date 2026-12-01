# Kruskal–Wallis H

**Asks** whether the groups' values differ in location (ranks, no normality needed).

**H₀** all groups come from one distribution. **H₁** at least one tends to larger values.

## Requirements
- Independent groups.
- Ordinal or continuous values.

## How it is computed
1. Rank all values together.
2. H from each group's mean rank against the overall mean rank, with a tie correction.
3. p from the χ² distribution with k − 1 degrees of freedom.

## Effect size
ε² = H / (N − 1).

## Next
A significant H: Dunn's test with Holm's correction for the pairs.

## Reference
Kruskal & Wallis (1952), *JASA* 47:583.
