# Repeated-measures ANOVA

**Asks** whether a measure changes across conditions measured on the same subjects.

**H₀** the condition means are equal. **H₁** at least one differs.

## Requirements
- Every subject measured once in every condition (long table: subject, condition, value).
- Sphericity; the Greenhouse–Geisser ε reports how far it is broken.

## How it is computed
1. Remove each subject's own mean (subject sum of squares).
2. F = conditions mean square / residual mean square.
3. Greenhouse–Geisser ε for sphericity.

## Effect size
Partial η² of the condition effect.

## Next
ε well below 1: report the corrected degrees of freedom; or a Friedman test.

## Reference
Greenhouse & Geisser (1959), *Psychometrika* 24:95.
