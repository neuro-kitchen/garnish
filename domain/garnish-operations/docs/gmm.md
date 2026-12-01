# Gaussian mixture

**Asks** groups as Gaussian blobs of any shape and size; the number of groups chosen by BIC.

## Requirements
- Numeric columns; enough rows per component for its covariance.

## How it is computed
1. Expectation–maximisation for every k from k_min to k_max (full covariances).
2. The k with the lowest BIC is kept.

## Effect size
BIC; each row's most likely component.

## Reference
Dempster, Laird & Rubin (1977); Schwarz (1978).
