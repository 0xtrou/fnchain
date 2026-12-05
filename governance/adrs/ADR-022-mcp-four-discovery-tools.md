# ADR-022 · MCP server: four tools for agent self-discovery

- Status: Accepted
- Date: 2026-12-05
- Supersedes: point 3 of [ADR-012](ADR-012-agent-first-mcp-and-llm-search.md): the three meta-tools, and one tool per API. The rest of ADR-012 stands.

## Context
On 2026-12-05 the founder asked for the MCP design to follow the Seitrace MCP server: four main tools that let an agent discover everything by itself ([DEC-023](../decisions/DEC-023-mcp-four-tools.md)).

Seitrace MCP (<https://github.com/Seitrace/seitrace-mcp>, MIT, read 2026-12-05):
- Its fixed tools are `list_resources` → `list_resource_actions` → `get_resource_action_schema` → `invoke_resource_action`, plus an optional `get_resource_action_snippet`.
- `tools/list` stays compact however many endpoints exist. Per-action detail is fetched only when needed.
- The tool descriptions say the order: start with resources, and fetch the schema before invoking.

One tool per API, as ADR-012 had it, would put 99 schemas into an agent's context. Most clients load every tool up front.

## Decision
1. **Exactly four tools**, in this order:

   | Tool | Input | Output |
   |---|---|---|
   | `list_resources` | `{ "query"?: string, "chain"?: string }` | `{ "resources": [{ "name": "evm.tx", "description", "actions": 3 }] }`. With `query`, resources are ranked by catalog search (ADR-012 §4) and each one lists its matching actions. |
   | `list_resource_actions` | `{ "resource": "evm.tx" }` | `{ "resource", "actions": [{ "name": "decode", "api_id": "evm.tx.decode", "summary", "tier", "credits" }] }` |
   | `get_resource_action_schema` | `{ "resource", "action" }` | `{ "api_id", "endpoint", "input_schema", "output_schema", "example": { "input", "output" }, "credits", "errors": ["evm.invalid_hex", …] }` |
   | `invoke_resource_action` | `{ "resource", "action", "payload": {…} }` | MCP result: `structuredContent` = the API JSON and `content[0].text` = its `summary`. On failure: `isError: true`, with the FR-GW-5 error (`type`, `code`, `fix`, `docs`, `pay_url`) as `structuredContent`. |

2. **Resource = `<chain>.<area>`, action = the last part of the API id.** For example, `evm.tx.decode` is resource `evm.tx`, action `decode`. Chain-agnostic APIs use the `multi.*` ids. No second naming scheme to learn.
3. **Only live APIs are listed:** those with an `ApiSpec` in a domain core. Catalog entries without code stay out of MCP.
4. **The data comes from code.** `gbx-docs` writes `packages/docs/generated/mcp.json`: resources, actions, schemas, examples (the golden vectors), credits and error codes. The MCP Worker compiles it in. It does not depend on every domain crate, and `docs:check` keeps it equal to the code ([ADR-020](ADR-020-error-codes-and-docs-from-code.md)).
5. **Calls go through the gateway** with the caller's own key, through a service binding. Metering, limits, failed-call-free billing and error codes are identical to HTTP. MCP `invoke` events carry `channel = mcp`.
6. Tool descriptions say the order ("Start here", "Call get_resource_action_schema before invoking"). `tools/list` order is fixed.
7. No snippet tool. Agents call the tool directly, and people get snippets from the docs site.

## Consequences
- `tools/list` is the same size at 10 APIs and at 1,000.
- An agent needs up to four round trips for its first call. After that it can go straight to invoke with a known resource and action.
- `GET /v1/search` and `list_resources(query)` share one search implementation.
