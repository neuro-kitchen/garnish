---
title: Documents and schemas
description: The pipeline spec and the session document, their versions and JSON Schemas.
---

These documents outlive the code that writes them, so each is versioned (`schema_version`) and
older files are migrated when they are opened:

| Document | Read by | Schema |
|---|---|---|
| Pipeline spec (`.toml`, `.json`) | `garnish run`, `garnish.pipeline`, the app, agents | [pipeline.schema.json](/garnish/schemas/pipeline.schema.json) |
| Session (`.json`) | the app, `garnish session`, agents (MCP) | [session.schema.json](/garnish/schemas/session.schema.json) |
| Figure (`.json`): layers of the grammar | `garnish plot`, `garnish.plot`, the app | [figure.schema.json](/garnish/schemas/figure.schema.json) |
| Chart (`.json`, `"kind": "sankey"`, …) | `garnish plot`, the app | [chart.schema.json](/garnish/schemas/chart.schema.json) |

Figures and charts are lienzo's types. A test fails when a committed schema differs from the code.
