# docs

Reference documentation generated from code ([ADR-020](../../governance/adrs/ADR-020-error-codes-and-docs-from-code.md)).

- `generator/`: the `fnchain-docs` Rust binary. It reads the error registries (`errors!`), each domain's API engine (ADR-027), the catalog and the pricing config. It also maintains `versions.lock.json`: the released schemas of every live major, so a minor or patch release that breaks callers fails `docs:check` (ADR-025).
- `generated/`: its output. Never edit it by hand.
  - `errors.json` and `errors/`: the error knowledge base.
  - `openapi.json` and `apis/`: the API reference.
  - `llms.txt`.
  - `mcp.json`: the data for the MCP server's four tools (ADR-022).
  - `pricing.md`.

```bash
bun run docs:build   # regenerate
bun run docs:check   # fail if generated/ differs from the code (run by the release gate)
```

To add a source, list it in `generator/src/registry.rs`.
