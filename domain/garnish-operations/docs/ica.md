# ICA

**Asks** independent, non-Gaussian sources mixed in the columns (FastICA).

## Requirements
- Numeric columns; as many or more columns than components.

## How it is computed
1. Whiten the data; FastICA fixed-point iterations with the chosen contrast (log-cosh by default).
2. Each row's source values.

## Reference
Hyvärinen & Oja (2000), *Neural Networks* 13:411.
