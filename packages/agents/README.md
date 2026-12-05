# agents

MCP server (ADR-022).

- `core/`: JSON-RPC, the four tools, search and invoke planning over `packages/docs/generated/mcp.json`.
- `workers/mcp` (`snapfzz-agents-mcp`, port 8792): Streamable HTTP at `POST /mcp`. Auth by Bearer API key or OAuth access token. Invoke goes through the `GATEWAY` binding with the caller's credential and a signed `X-Snapfzz-Channel: mcp`.
- `dev/`: local-only stack and `flow.ts` proof (uses the `dev-fixture` feature, never shipped).

Run the proof: see the header of `dev/flow.ts`. Full stack: `bun run dev:stack`.
