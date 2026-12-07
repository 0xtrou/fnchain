# ADR-048 · One full-text search for MCP, `GET /v1/search` and the CLI; llms.txt and llms-full.txt from code

- Status: Accepted
- Date: 2026-12-07
- Depends on: ADR-012, ADR-020, ADR-022, ADR-033, ADR-036

## Context
ADR-012 §4 and ADR-022 promise one search for MCP `list_resources(query)` and `GET /v1/search`, hybrid BM25 plus embeddings. What shipped was a word-contains ranking in the MCP Worker that cut results at 20 resources, missed plurals and typos, and returned a bare empty list on no match; `GET /v1/search` did not exist although the `route_not_found` fix pointed to it; the CLI ranked the website's index on its own and put "coming soon" APIs ahead of live ones. The founder asked that every search an agent uses be full-text with nothing missed. On the agent path, `llms.txt` linked 38 Markdown pages that returned 404, had no MCP, CLI, error, limit or job guidance, and there was no `llms-full.txt`.

## Decision
- **One implementation** in `snapfzz_agents_core::search`, pure Rust: MCP `list_resources`, the gateway's `GET /v1/search` and, through it, `snapfzz search` use it.
- **Documents at build time.** `snapfzz-docs` writes `packages/docs/generated/search.json`: one document per live API and per local tool with id, catalog name, summary, description and `io`, tags (chain aliases such as ethereum or btc, what short id parts stand for, group name, dependencies), schema field names and descriptions, short example words, error codes and version lines. The Workers compile it in and build the postings once per isolate (about 40 documents, 130 KB). `docs:check` keeps it equal to the code.
- **Matching.** Case, accent and punctuation folded; ids, snake_case and camelCase split; light English stemming; prefixes; one edit (with swaps) on words of five letters or more; stop words dropped from a query only when it has other words.
- **Ranking.** BM25F with field boosts (id 5, name 4, summary 3, tags 2, description 1.5, schema 0.6, examples and errors 0.4, versions 0.3), multiplied by the share of query words found; ties break on the id.
- **Nothing dropped.** Every document that matches a word is counted in `total` and reachable with `offset` (`limit` up to 100, `next_offset`, a `note` when paged). An empty or `*` query lists everything. No match returns close index words in `suggestions` and a `hint`.
- **`GET /v1/search?q=&chain=&kind=&offset=&limit=`** on the gateway: free, no key, no raw event, `Cache-Control: public, max-age=60`. The edge guard bounds one address with a new burst rule `burst-search` (120 a minute, ADR-033).
- **Embeddings are deferred.** The hybrid ranking of ADR-012 stays the target; BM25F alone is its documented fallback and meets the recall test today. Add the vectors when the catalog or the intents test shows a need.
- **llms.txt and llms-full.txt are generated** by `snapfzz-docs` from the engines, the catalog, the pricing and jackpot config and the error registries, following llmstxt.org (H1, summary blockquote, link sections, `Optional` last). The web build copies them and every generated Markdown page (`apis/`, `local/`, `errors/`, `pricing.md`, `errors.json`) to `public/`, so each link and each relative link between pages resolves; `packages/web/tests/agent-docs.test.ts` checks links and counts.

## Consequences
- Search quality is a test, not a hope: `packages/agents/core/tests/search.rs` searches every live API and local tool by id (first hit), name and each word of the name and summary (100% recall), 22 natural requests (top three), typos, plurals, accents, paging and no-match answers.
- The gateway depends on `snapfzz-agents-core` for the search only. The MCP Worker's tool `list_resources` gains `offset`, `limit`, `total`, `next_offset`, `local_tools`, `suggestions` and `hint`; existing fields are kept.
- The CLI's `search` 1.1.0 calls `GET /v1/search` and falls back to the website index while the gateway is not deployed.
- Deploy: the gateway (new route) and the security snapshot need nothing new; the web app must be rebuilt so `public/` carries the Markdown pages.
