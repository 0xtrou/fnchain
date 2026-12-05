# ADR-008 · Agents reach us through MCP and x402

- Status: Superseded by ADR-012
- Date: 2026-12-03

## Context
AI agents need to decode, build, quote and verify on-chain data without holding keys. They discover tools through MCP and increasingly pay per call with x402 (HTTP 402 + USDC).

## Decision
- A remote MCP server (Rust, on Workers) generated from `apis.json` + Rust schemas. Tool name = API id.
- x402 for keyless calls on `instant` and `light` tiers at about 10× plan price per credit, with a hint to subscribe.
- Responses include a short `summary` where useful and stay compact to save agent tokens.

## Consequences
- Agents become a distribution channel to developers.
- The MCP server and x402 flow are Phase 3 in the SRS, after the MVP APIs.
