---
title: Documents and schemas
description: The pipeline spec and the session document, their versions and JSON Schemas.
---

Two documents outlive the code that writes them, so both are versioned (`schema_version`) and
older files are migrated when they are opened:

| Document | Read by | Schema |
|---|---|---|
| Pipeline spec (`.toml`, `.json`) | `garnish run`, `garnish.pipeline`, the app, agents | [pipeline.schema.json](/garnish/schemas/pipeline.schema.json) |
| Session (`.json`) | the app, `garnish session`, agents (MCP) | [session.schema.json](/garnish/schemas/session.schema.json) |

`garnish spec --schema` prints the pipeline spec's schema for the version you have installed.
