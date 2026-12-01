# Polynomial fit

**Asks** a curved relation between x and y as a polynomial of a chosen degree.

## Requirements
- Two numeric columns; more points than the degree plus one.

## How it is computed
1. Least squares on 1, x, x², … (QR, so it stays stable).
2. Coefficients with standard errors, R² and RMSE.

## Effect size
R² (it always grows with the degree: compare degrees with care).

## Reference
Gauss (1809).
