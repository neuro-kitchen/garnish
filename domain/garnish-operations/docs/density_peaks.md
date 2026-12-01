# Density peaks

**Asks** groups centred on points that are dense and far from denser points.

## Requirements
- Numeric columns; a distance scale (cutoff) in the columns' units.

## How it is computed
1. Each point's local density ρ and its distance δ to the nearest denser point.
2. The k points with the largest ρ·δ are centres; others join their nearest denser neighbour.

## Reference
Rodriguez & Laio (2014), *Science* 344:1492.
