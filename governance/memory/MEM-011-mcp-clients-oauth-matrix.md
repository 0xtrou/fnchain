# MEM-011 · What MCP clients need from our OAuth server

- Date: 2026-12-05.
- Renamed clients:
  - Cursor is now **Grok Build** (xAI, announced 2026-11-30); `cursor://` deeplinks still work.
  - Windsurf is now **Devin Desktop**.
- ChatGPT custom MCP servers accept OAuth only, with no API-key option.
- Claude:
  - needs the callbacks `https://claude.ai/api/mcp/auth_callback` and `https://claude.com/api/mcp/auth_callback`;
  - uses only the first `authorization_servers` entry;
  - times out discovery, DCR and token calls after 10 s.
- To serve every popular client, the authorization server needs:
  - both CIMD and DCR;
  - PKCE S256;
  - RFC 8707 `resource` and RFC 9207 `iss`;
  - refresh-token rotation;
  - loopback redirects on any port.
- Full matrix: `governance/product/design/agent-connect-oauth.md`.
- Related: ADR-012, DEC-011.
