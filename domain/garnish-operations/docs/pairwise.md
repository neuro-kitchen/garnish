# Pairwise tests

**Asks** which pairs of groups differ, each pair tested and the p-values adjusted together.

## Requirements
- Independent groups.
- Welch t (default) or Mann–Whitney (ranks) per pair.

## How it is computed
1. Every pair of groups is tested.
2. p-values adjusted for the number of pairs: Holm (default), Bonferroni, Šidák, Benjamini–Hochberg or none.

## Effect size
Per pair: Cohen's d (t) or rank-biserial r (ranks).

## Reference
Holm (1979), *Scand. J. Stat.* 6:65.
