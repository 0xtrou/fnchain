# docs

Reference documentation generated from code ([ADR-020](../../governance/adrs/ADR-020-error-codes-and-docs-from-code.md)).

- `generator/`: the `gbx-docs` Rust binary. It reads the error registries (`errors!`), the `ApiSpec` lists of each domain core, the catalog and the pricing config.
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
