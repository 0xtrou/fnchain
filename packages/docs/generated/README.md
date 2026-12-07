# Generated reference (version 0.1.4)

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

Everything in this folder is generated from code. The release gate runs `bun run docs:check` and blocks a merge into main when a file here differs from what the code produces.

| File | Source |
|---|---|
| [`errors/`](errors/README.md), `errors.json` | `errors!` registries (182 codes) |
| [`apis/`](apis/README.md), `openapi.json`, `llms.txt`, `mcp.json` | each domain's API engine (34 live APIs, 34 live versions) + catalog |
| [`local/`](local/README.md) | catalog entries that run in the CLI (4 free local tools) |
| [`pricing.md`](pricing.md) | `packages/pricing/*.json` |
| `../versions.lock.json` | released schemas per major; minor and patch must stay backward compatible |
