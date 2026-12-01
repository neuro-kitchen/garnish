# Log-rank test

**Asks** whether two survival curves differ.

**H₀** the two groups have the same survival. **H₁** they do not.

## Requirements
- Time, event and a group column with exactly two groups.
- Proportional hazards for the most power.

## How it is computed
1. At each event time, observed against expected events in one group.
2. χ² with 1 degree of freedom (Mantel–Haenszel).

## Reference
Mantel (1966); Peto & Peto (1972).
