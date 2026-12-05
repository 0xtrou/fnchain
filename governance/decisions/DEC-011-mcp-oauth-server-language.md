# DEC-011 · MCP OAuth server: Rust or a TypeScript exception

- Status: Open
- Raised: 2026-12-03 to 2026-12-05 (was Q-11 in the old `memory/open-questions.md`).
- **Question:** The MCP OAuth authorization server has no Rust library on Workers. Write it in Rust (`auth` Worker, recommended) or allow `workers-oauth-provider` (TypeScript) as an exception to ADR-005?
- **Notes:** Requirements in `governance/product/design/agent-connect-oauth.md` (MEM-011). API-key auth works from day one either way.
- **Needed by:** Before Phase 1 MCP OAuth.
- Decided by: — (Founder)
- To decide: write a new DEC record that supersedes this one, then an ADR if it changes the platform.
