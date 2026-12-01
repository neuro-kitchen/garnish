# Linear regression

**Asks** how much y changes per unit of x, and how well a line fits.

**H₀** the slope is 0. **H₁** it is not.

## Requirements
- Two numeric columns.
- Roughly linear relation, independent residuals of similar spread (check the residual plot).

## How it is computed
1. Least squares: slope = cov(x, y) / var(x), intercept = mean(y) − slope · mean(x).
2. Standard errors of both; t for the slope with n − 2 degrees of freedom.

## Effect size
R²: the share of y's variance the line explains.

## Reference
Galton (1886); Legendre (1805).
