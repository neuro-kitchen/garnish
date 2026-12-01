# Paired t-test

**Asks** whether paired measurements (before and after, left and right) differ on average.

**H₀** the mean of the differences is 0. **H₁** it is not.

## Requirements
- Two columns measured on the same units, one pair per row.
- The differences roughly normal, or more than about 30 pairs.

## How it is computed
1. d = x − y for every pair with both values.
2. t = mean(d) / (sd(d) / √n), n − 1 degrees of freedom.

## Effect size
Cohen's d of the differences (mean / SD of the differences).

## Next
Not normal: Wilcoxon signed-rank.

## Reference
Student (1908).
