# Wilcoxon signed-rank

**Asks** whether paired measurements differ (ranks of the differences, no normality needed).

**H₀** the differences are symmetric around 0. **H₁** they are not.

## Requirements
- Two columns measured on the same units, one pair per row.
- Differences that are at least ordinal; zero differences are dropped.

## How it is computed
1. d = x − y; drop zeros; rank |d|.
2. W from the signed rank sums.
3. p by the normal approximation (or exact for small samples).

## Effect size
Matched-pairs rank-biserial r.

## Reference
Wilcoxon (1945), *Biometrics Bull.* 1:80.
