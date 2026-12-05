# Design

| Doc | What it covers | Status |
|---|---|---|
| [`phase-0-technical-design.md`](phase-0-technical-design.md) | How to build Phase 0 (foundation) and the agent path of Phase 1: workspace, gateway, Account DO, D1, metering, errors, search, MCP, CI, task breakdown | Draft for implementation |
| [`agent-connect-oauth.md`](agent-connect-oauth.md) | Connecting agents: supported MCP clients, one-click links, OAuth server requirements, API-key fallback, CLI | Draft for implementation |
| UI design canvas: <https://claude.ai/artifact/7VPXk6KgGKYitfSfUVwfKo> (private to the owner) | Visual direction for the website and dashboard ([ADR-0013](../decisions/0013-international-market-english-first.md)) | Full SaaS site, awaiting owner review. Marketing: Home, Pricing, Docs (Connect an agent), Blog, Legal (Terms), Sign in. App: Overview, Settings / API keys, Billing, Draws, Pay link. Shared components: Nav, Footer, App sidebar |

Decisions behind these: [ADR-0012](../decisions/0012-agent-first-mcp-and-llm-search.md) (agent-first, MCP + LLM search in Phase 1) and [ADR-0013](../decisions/0013-international-market-english-first.md) (international, English-first).
