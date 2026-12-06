# ADR-034 · mcpfs option: MCP resources and one skill

- Status: Accepted
- Date: 2026-12-06
- Builds on: [ADR-022](ADR-022-mcp-four-discovery-tools.md) (four tools, unchanged), [ADR-020](ADR-020-error-codes-and-docs-from-code.md) (data from code), [ADR-026](ADR-026-one-time-feedback-urls.md) (feedback URLs)

## Context
On 2026-12-06 the founder asked for an option to use OpenAI's mcpfs ("thêm 1 option để sử dụng chuẩn mcp mới này của openai").

mcpfs (<https://github.com/openai/mcpfs>, Apache-2.0, Rust, read 2026-12-06) is a client, not a new protocol. It mounts one or more ordinary MCP servers as a read-only Linux filesystem (FUSE, or virtio-fs for a VM):
- `tools/<name>`: each tool as a Bash script. `--help` prints the name, description and schemas (64 KiB cap). Flags become arguments. Output is `structuredContent` when present, else the content array.
- `resources/<scheme>/<authority>/<path>`: each entry of `resources/list`. File size comes from the listing's `size`. A read result's `ttlMs` shortens the 30-second cache.
- `skills/<name>/…`: from the MCP Skills extension (`io.modelcontextprotocol/skills`, SEP-2640). mcpfs checks each file's SHA-256 digest and size on open. Listed `skill://` resources also appear under `skills/`.
- `search`: a local substring search over names and descriptions.
- Auth: a bearer token from `MCPFS_BEARER_TOKEN`. Transport: Streamable HTTP. Discovery runs once per mount and follows pagination. Limits: 262,144 nodes and a 64 MiB catalog. Each resource read or tool call is cancelled after 5 seconds without an answer.

Until now our server advertised only `tools`. A mount would have shown four tool scripts and nothing to read.

## Decision
1. **No new endpoint.** mcpfs connects to `https://mcp.snapfzz.com/mcp` with an API key in `MCPFS_BEARER_TOKEN`, like any MCP client. The four tools stay exactly as in ADR-022.
2. **The server adds MCP resources** (capability `resources`, no `subscribe`, no `listChanged`), all from data compiled into the Worker:

   | URI | Content | Source |
   |---|---|---|
   | `snapfzz://catalog` | every live API: summary, endpoint, credits | `mcp.json` |
   | `snapfzz://api/<api-id>` | one API: what it does, endpoint, version, credits, input and output schema, the golden-vector example, error codes | `mcp.json` |
   | `snapfzz://pricing` | plans, credits per tier, benefits, draw odds | generated `pricing.md` |
   | `snapfzz://errors` | every error code: status, retry, title, fix | generated `errors.json` |
   | `skill://snapfzz/SKILL.md`, `skill://snapfzz/references/REFERENCE.md` | the skill files | `packages/agents/core/skill/` |

   - `resources/list` pages 50 entries at a time. The cursor is always a string; a bad cursor is `-32602` with `agents.invalid_cursor` in `data.error`.
   - `resources/read` returns one text content with `mimeType` (`text/markdown` for every resource today) and `ttlMs: 300000`. An unknown URI is `-32002` (MCP 2025-11-25) with `agents.unknown_uri` in `data.error` and the URI in `data.uri`.
   - `resources/templates/list` offers `snapfzz://api/{api_id}`.
   - Every listing has `mimeType` and the exact byte `size`. A test keeps every compiled-in body under 64 KiB.
3. **One skill, `snapfzz`, through the Skills extension.** The server declares `extensions: { "io.modelcontextprotocol/skills": { "directoryRead": false } }`, and implements `skills/list` (one entry, no cursor) and `skills/get` (unknown URI: `-32602`, `agents.unknown_uri`). The entry's `frontmatter` is the `SKILL.md` frontmatter verbatim, and `resources` lists both files with `sha256:<hex>` digests and byte sizes computed from the compiled-in bytes. SKILL.md tells an agent how to find an API with `list_resources`, call it, read credits and errors, and report through `_meta.feedback_url`. It quotes no prices: it points to `snapfzz://pricing` ([ADR-010](ADR-010-catalog-and-config-as-source-of-truth.md)).
4. **Tool results stay JSON.** Every tool result carries `structuredContent` next to its text, so `tools/<name>` prints clean JSON. Tests check that every input property has a type and a description, so `--help` reads well.
5. **Server instructions** name the resources and `skill://snapfzz/SKILL.md`, so clients without the extension still find the skill.
6. **Web.** `/docs` (section "Mount as a folder") and `/app/connections` show mcpfs, labelled "Developer preview", with one copyable block per command: install from mcpfs's current commit, `export MCPFS_BEARER_TOKEN="$SNAPFZZ_API_KEY"`, mount, examples, `fusermount3 -u`.

## What we do not expose
- No `resources/subscribe` and no list-change notifications: the content changes only with a deploy.
- No `resources/directory/read`: the skill is static and fully listed.
- No account data (usage, keys, logs, billing) as resources. Those stay behind the HTTP API and the dashboard.
- No prompts. mcpfs has no mapping for them.
- No per-error resources: one index keeps the mount small.

## Known client issues
From the open issues and pull requests of openai/mcpfs, read 2026-12-06. No maintainer had replied to any of them.
1. **Empty skills settings panic** (issue and PR #2). `"io.modelcontextprotocol/skills": {}` makes mcpfs panic at `vfs/src/mcp.rs:700` and leaves an empty mount. We always send `{"directoryRead": false}`; a test checks it is never empty.
2. **Non-string cursors truncate the skills catalog** (PR #18). Our cursors are always strings, or absent on the last page; tests cover resources and skills.
3. **Discovery fallback and the 5-second timeout** (issue #4). mcpfs tries `server/discover` first and falls back to `initialize` after 10 seconds. We answer `server/discover` at once with JSON-RPC `-32601`. `initialize`, resource reads and the three discovery tools answer from memory. Only `invoke_resource_action` waits on the gateway; responses are never streamed.
4. **Stale cache after a cancelled call** (PRs #15, #19). Our tools never change a resource, and `ttlMs` is 300,000 (mcpfs keeps at most 30 seconds).
5. **Content-Type and MIME** (PRs #14, #16). The Worker sends `application/json`. Every resource has a `mimeType`.
6. **Unbounded response buffering in rmcp 3.6.0** (issue #3, fixed in rmcp 3.9.0). Responses stay small: paged listings and bodies under 64 KiB. The web copy installs mcpfs from its current commit.

## Consequences
- A mount shows `tools/` (4 scripts), `resources/snapfzz/{catalog,pricing,errors,api/<id>}`, `resources/skill/snapfzz/…`, `skills/snapfzz/{SKILL.md,references/REFERENCE.md}` and `search`.
- Other resource-aware MCP clients get the same documents and the skill.
- `docs:check` keeps the compiled-in pages equal to the code. A new API appears as a resource with no extra work.
- Verified on 2026-12-06 by running mcpfs's own VFS code (discovery, digest checks, reads, tool calls) against a local server built on `snapfzz-agents-core`. A FUSE mount against production was not run.
