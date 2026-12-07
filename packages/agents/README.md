# agents

MCP server (ADR-022, ADR-034).

- `core/`: JSON-RPC, the four tools and invoke planning over `packages/docs/generated/mcp.json`.
  - `search/`: the one full-text search (ADR-048) over `packages/docs/generated/search.json`, used by `list_resources`, the gateway's `GET /v1/search` and through it `snapfzz search`. BM25F with field boosts, stems, prefixes, one typo, paging with a total, suggestions on no match. `tests/search.rs` is the recall and ranking test.
  - `resources.rs`, `pages.rs`: read-only resources (`resources/list` paged by string cursor, `resources/read` with `ttlMs`, `resources/templates/list`): `snapfzz://catalog`, `snapfzz://api/<api-id>`, `snapfzz://pricing` (generated `pricing.md`), `snapfzz://errors` (generated `errors.json`).
  - `skills.rs`, `skill/`: the `snapfzz` skill through the MCP Skills extension (`skills/list`, `skills/get`, SHA-256 digests and sizes), also readable at `skill://snapfzz/...`. Edit the files in `skill/`; keep the frontmatter to flat `key: value` lines.
  - Errors: `agents.unknown_uri` and `agents.invalid_cursor` come back as JSON-RPC errors with the error object in `data.error`.
- `workers/mcp` (`snapfzz-agents-mcp`, port 8792): Streamable HTTP at `POST /mcp`. Auth by Bearer API key or OAuth access token. Invoke goes through the `GATEWAY` binding with the caller's credential and a signed `X-Snapfzz-Channel: mcp`.
- `dev/`: local-only stack and `flow.ts` proof (uses the `dev-fixture` feature, never shipped).

Clients: any MCP client over Streamable HTTP, including OpenAI's mcpfs, which mounts the server as a read-only folder (ADR-034, MEM-030).

Run the proof: see the header of `dev/flow.ts`. Full stack: `bun run dev:stack`.
