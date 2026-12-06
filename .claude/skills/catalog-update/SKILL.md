---
name: catalog-update
description: Add, change or remove an API in packages/catalog/apis.json and regenerate the catalog docs. Use whenever the list of APIs, their endpoints, tiers or runtimes changes.
---

# Update the API catalog

`packages/catalog/apis.json` is the source of truth ([ADR-010](../../../governance/adrs/ADR-010-catalog-and-config-as-source-of-truth.md)).

## Fields
| Field | Rule |
|---|---|
| `id` | `<chain>.<area>.<action>`, lowercase, stable forever once shipped |
| `endpoint` | `POST /v1/...`; append ` (job)` for async; a local tool has no suffix |
| `name`, `io` | English display name and "input → output" line, shown on the site and in docs (ADR-013) |
| `name_vi`, `io_vi` | Vietnamese copy of the same, kept like `*_vi` in `packages/pricing` |
| `chain` | `evm`, `solana`, `ton`, `sui`, `bitcoin`, `multi` |
| `group` | one of the ids in `groups`; a group has `name` and `summary` (English, shown in the docs: what its APIs do), and `why` (internal rationale, never shown) |
| `volume` | 1–5 estimated market call volume (judgment) |
| `compute` | 1–5 (1 <5 ms, 2 5–100 ms, 3 0.1–5 s, 4 container, 5 GPU) |
| `credit_tier` | `instant`, `light`, `document`, `heavy`, `container`, `local` — must exist in `packages/pricing/credit-tiers.json` |
| `versions` | released majors (ADR-025): `[{ major, status: beta\|stable\|deprecated\|sunset, credit_tier, released_at, deprecated_at, sunset_at, host? }]`, ascending, at most 3 not sunset, sunset at least 90 days after deprecation. Each major may have its own tier. `host: "vps"` runs that major on the engine host when it is too heavy for a Worker (ADR-045, runtime `worker` or `queue-r2` only). Empty until the API has code; every non-sunset major needs a builder in the domain engine (ADR-027) |
| `credits_per_call` | the tier's credits as a credit string (`"0.001"`, ADR-029), checked by `catalog:check`; `null` for `local` (free, runs in the CLI) |
| `runtime` | `worker`, `browser-run`, `queue-r2`, `container`, `local` (runs in the CLI, free, never hosted: DEC-062, ADR-041) |
| `local` | only with runtime `local`: `{ command, input, output, example }`. `command` starts with `snapfzz `. Such a tool has tier `local`, no `versions`, no engine; `snapfzz-docs` writes its page in `packages/docs/generated/local/` and the gateway answers `local_tool` |
| `dependencies` | services besides the Worker: `RPC`, `GPU`, `BR`, `CT`, `ST` (storage network), `LLM` (≥2 providers), `DR` (drand), `JWKS`, `ABI`, `BND` (4337 bundler), `PRC` (historical prices) |
| `llm` | `none`, `optional`, `multi-provider` |
| `hard_to_copy` | one sentence why, or `null` |

Our backend is Rust: if the only good implementation is a non-Rust tool, the runtime is `container`, not `worker`.

## Steps
1. Edit `apis.json` (keep 2-space JSON).
2. `bun run catalog:build` to regenerate `packages/catalog/README.md`.
3. `bun run catalog:check && bun run config:check`.
4. `explorer.html` is a design-time snapshot: update it only if the owner wants the interactive view refreshed.
5. If the change reflects a product decision (removing a group, new chain), write an ADR.
