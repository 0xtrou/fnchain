# ADR-012 · Agent-first: MCP and LLM search ship with the MVP

- Status: Accepted. Point 3 (meta-tools) superseded by [ADR-022](ADR-022-mcp-four-discovery-tools.md).
- Date: 2026-12-05
- Supersedes: [ADR-008](ADR-008-agent-channel-mcp-x402.md)

## Context
The owner set the priority on 2026-12-05: "easy for agent first", with MCP and "search with LLM". ADR-008 had put the MCP server and x402 in Phase 3, after the MVP APIs. With 99 APIs (and more coming), exposing every API as an MCP tool fills an agent's context and lowers tool-selection accuracy (Anthropic reports accuracy dropping past 30–50 loaded tools). Research on 2026-12-05 (see `governance/memory/`):
- MCP spec 2026-07-28 is stateless over Streamable HTTP (no `initialize`, no session id; `server/discover` required). That fits plain Workers.
- The official Rust SDK `rmcp` does not compile to wasm32 (issue closed as not planned), so a Workers MCP server in Rust is hand-rolled JSON-RPC.
- Workers AI `@cf/baai/bge-m3` (multilingual embeddings) is callable from Rust through the `Ai` binding; Vectorize has no `worker` crate binding.

## Decision
0. **AI-first. Agents use the service; humans watch and pay** (owner, 2026-12-05: "mọi thứ là do ai-first, UI/UX cho human xem", "pay dễ dàng cho human, sử dụng dịch vụ dễ dàng cho agent").
   - Everything an agent needs (sign-up, keys, search, schemas, calls, jobs, errors, usage) works through MCP, the CLI and HTTP with no web page.
   - The web UI is for people: see what their agents did and spent, set limits, and pay. It is not where work happens.
   - Paying is one step for a person. When an agent needs money (no credits, plan too low, trial ending), the error carries a `pay_url`: a checkout link the agent shows its human. One click opens a prefilled checkout (plan or top-up, card through Polar or USDC); after payment the agent's next call works with no new setup.
1. **Agents are the primary user.** Every API is designed to be found, understood and called by an agent without a human reading docs.
2. **MCP server moves to Phase 1** (ships with the first MVP APIs). Rust Worker `workers/mcp`, stateless Streamable HTTP per MCP 2026-07-28, JSON-RPC written by hand with `serde`; tool schemas from the same `schemars` types as OpenAPI.
3. **Three meta-tools first**, so context stays small whatever the catalog size:
   - `search_apis(query, chain?, limit?)` → ranked API ids with one-line descriptions, tier and credits.
   - `describe_api(id)` → input/output JSON Schema, one example, credits.
   - `call_api(id, input)` → the API response (with `summary`).
   Every catalog API is **also** listed as its own tool (name = API id) for clients that do tool search themselves; `tools/list` order is deterministic.
4. **LLM search** over the catalog, shared by MCP, the website and `GET /v1/search?q=`:
   - Hybrid ranking: BM25 over id, name, description, tags and example intents (in-memory, built from `apis.json` at build time) + cosine similarity on `bge-m3` embeddings precomputed at build time and stored in the Worker bundle (99 × 1024 floats ≈ 400 KB; move to Vectorize past ~5k entries).
   - The query embedding is computed per request with Workers AI; if Workers AI fails, BM25 alone answers.
   - Search is free (0 credits) and rate-limited.
5. **Machine-readable everything**, generated from `apis.json` and the Rust schemas: `/llms.txt`, `/llms-full.txt`, every docs page as `.md`, `/openapi.json`.
6. **Errors an agent can act on**: the FR-GW-5 error object gains optional `fix` (one sentence), `docs` (a `.md` URL), `pay_url` (checkout link for a person, on `insufficient_credits` and `forbidden_tier`) and context fields (`credits_required`, `credits_remaining`, `retry_after_s`).
7. **Auth for agents**: API key in `Authorization`, or OAuth 2.1 for MCP (resource server per the MCP spec: RFC 9728 metadata, audience check). **x402** for keyless calls on `instant` and `light` tiers stays as in ADR-008 and moves to Phase 2.
8. Catalog entries gain `summary_en`, `tags` and `example_intents` (English) to feed search; see the `catalog-update` skill.

## Consequences
- Phase 1 grows by the MCP Worker, the search index build step and the machine-readable docs; Phase 3 shrinks to OAuth polish and x402 extras.
- `apis.json` needs English descriptions and intents for all 99 APIs before search quality is acceptable.
- OAuth for MCP has no Rust library on Workers; Phase 1 ships API-key auth for MCP, OAuth follows.
- Search quality is measured with a fixed set of intent → expected API pairs in CI (top-3 hit rate).
