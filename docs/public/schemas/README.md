# JSON Schemas

Generated from the types of the documents that outlive their code (ARCHITECTURE.md, Contracts):
`pipeline.schema.json` (garnish-pipeline `PipelineSpec`) and `session.schema.json` (garnish-session
`Document`). A test fails when a committed schema differs from the types; regenerate with
`UPDATE_SCHEMAS=1 cargo xtask test -- committed_schema_is_current` and commit the result.

Not generated yet in a fresh project: run that command once after `cargo generate`.
