# MEM-030 · How mcpfs reads an MCP server

- Date: 2026-12-06.
- Source: the openai/mcpfs source (README, `vfs/src/mcp.rs`, `vfs/src/cache.rs`, `vfs/src/tool.rs`, `tests/mcp_server.py`) and its open issues and pull requests, read on this date; SEP-2640 (Skills extension) on modelcontextprotocol.io.
- Related: ADR-034, ADR-022, `packages/agents/core/src/{resources,skills}.rs`.

- **Handshake:** sends `server/discover` (protocol `2026-07-28`) first, then `initialize` after a `-32601` answer, or after 10 seconds if there is none. Uses rmcp 3.6.0 with Streamable HTTP; `MCPFS_BEARER_TOKEN` goes in `Authorization: Bearer`. A stateless server with no `Mcp-Session-Id` works.
- **Discovery:** `resources/list`, `skills/list` (only when `capabilities.extensions["io.modelcontextprotocol/skills"]` exists) and `tools/list` in parallel, once per mount, following string `nextCursor` values. `directoryRead: true` makes it call `resources/directory/read` for skills with `"resources": "dynamic"`. Reading `settings["directoryRead"]` panics when the settings object is empty (issue #2).
- **Files:** a listing's `size` is the file size until it is opened. Skill files must match their manifest `size` and `sha256:<64 lowercase hex>` digest, or the read fails. `skill://` resources and skill files share an inode.
- **Cache:** up to 256 entries and 16 MiB per server, 30 seconds by default. `ttlMs` on the `resources/read` result (top level, next to `contents`) shortens it; anything longer is held to 30 seconds. A tool call clears the server's cache.
- **Timeouts:** each resource read and tool call is cancelled after 5 seconds without a response. Responses and SSE events are limited to 16 MiB.
- **Tools:** `--help` shows the schema with one option per property; a property whose type is a union like `["integer","string"]` takes JSON first, then falls back to a string. Output is `structuredContent` when present, else the content array.
- **Proven here:** on 2026-12-06 mcpfs's own VFS code ran against a local server built on `snapfzz-agents-core` (scratch harness, not in the repo): discovery, digest checks, 16 resource reads and two tool calls passed. No FUSE mount was available.
