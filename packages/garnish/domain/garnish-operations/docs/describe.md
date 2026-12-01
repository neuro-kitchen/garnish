# Describe

**Asks** the centre and spread of a measure, overall or per group.

## Requirements
- Numbers in the measure; missing values are counted and left out.

## How it is computed
1. n, missing, mean, standard deviation, standard error.
2. Median and quartiles (linear interpolation, as NumPy).
3. A t-based confidence interval of the mean at the chosen level.

## Next
Run a test once the groups look comparable.

## Reference
Student (1908), *The probable error of a mean*.
