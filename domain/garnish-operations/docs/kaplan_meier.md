# Kaplan–Meier

**Asks** the probability of 'surviving' (no event yet) over time, per group.

## Requirements
- A time column and an event column (1 or true: the event happened; 0: censored).
- Censoring unrelated to the outcome.

## How it is computed
1. At each event time: S(t) = S(t⁻) · (1 − events / at risk).
2. Greenwood's standard error; log–log confidence interval.

## Effect size
The median survival time.

## Next
Compare two curves with the log-rank test.

## Reference
Kaplan & Meier (1958), *JASA* 53:457.
