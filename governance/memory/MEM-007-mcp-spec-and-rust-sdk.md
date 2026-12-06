# MEM-007 · MCP 2026-07-28 is stateless; no Rust SDK on wasm

- Date: 2026-12-05 (modelcontextprotocol.io, github.com/modelcontextprotocol/rust-sdk).
- MCP spec 2026-07-28:
  - stateless: no `initialize`, no session id;
  - `server/discover` is required;
  - Streamable HTTP;
  - JSON Schema 2020-12 tool schemas;
  - DCR is deprecated in favour of Client ID Metadata Documents.
- The official Rust SDK `rmcp` 3.12 does not build for wasm32 (issue #379, closed as not planned). The MCP Worker hand-rolls JSON-RPC.
- Related: ADR-012.
