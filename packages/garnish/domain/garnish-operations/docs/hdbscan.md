# HDBSCAN

**Asks** dense groups of any shape, leaving sparse rows as noise; no k to choose.

## Requirements
- Numeric columns.
- min_cluster_size: the smallest group that counts.

## How it is computed
1. Mutual reachability distances, a minimum spanning tree, the condensed cluster hierarchy.
2. Clusters kept by excess of mass; noise is labelled −1 (shown as missing).

## Reference
Campello, Moulavi & Sander (2013).
