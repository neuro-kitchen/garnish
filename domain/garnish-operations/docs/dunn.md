# Dunn's test

**Asks** which pairs of groups differ after a significant Kruskal–Wallis.

## Requirements
- The assumptions of Kruskal–Wallis.

## How it is computed
1. Each pair's difference of mean ranks over its standard error (with ties corrected).
2. p from the normal distribution, adjusted (Holm by default).

## Reference
Dunn (1964), *Technometrics* 6:241.
