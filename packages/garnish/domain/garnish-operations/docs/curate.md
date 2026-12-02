# Curate

**Asks** what the table is after Explore's steps (drop, fill, filter, sort, derive, group).

## Requirements
- The steps (JSON), as `session.json` keeps them. None: the table as it is.

## How it is computed
1. The enabled steps run in order; the source file is never changed.
2. A step that fails stops the op and is named.
