# Curve fit

**Asks** a model curve through the points: exponential, 4-parameter logistic (dose–response), Gaussian or Michaelis–Menten.

## Requirements
- Two numeric columns, x within the model's domain (positive x for 4PL and Michaelis–Menten).
- Starting values are estimated from the data.

## How it is computed
1. Levenberg–Marquardt nonlinear least squares.
2. Parameters with standard errors from the Jacobian; R², RMSE, whether it converged.

## Effect size
R² and RMSE.

## Reference
Levenberg (1944); Marquardt (1963).
