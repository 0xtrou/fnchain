# DEC-023 · MCP server with four discovery tools, after Seitrace MCP

- Status: Decided
- Decided: 2026-12-05 by Founder ("Về kiến trúc mcp server tham khảo repo seitrace mcp, chia ra 4 tools chính để agent self discover em nhé").
- **Decision:** the MCP server exposes `list_resources`, `list_resource_actions`, `get_resource_action_schema` and `invoke_resource_action`. Details: [ADR-022](../adrs/ADR-022-mcp-four-discovery-tools.md).
- Decided by: Founder
- Depends on: DEC-020, DEC-021
- Supersedes: the three meta-tools and per-API tools in ADR-012 §3
