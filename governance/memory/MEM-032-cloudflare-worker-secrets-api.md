# MEM-032 · Cloudflare API for Worker secrets

- Date: 2026-12-06 (Cloudflare API docs, read 2026-12-06: developers.cloudflare.com/api/resources/workers/subresources/scripts/subresources/secrets/).
- List names: `GET /accounts/{account_id}/workers/scripts/{script}/secrets`. Docs: "List the names of secrets bound to a Worker script". The example result is `[{"name", "type"}]` with no value.
- Add or replace: `PUT /accounts/{account_id}/workers/scripts/{script}/secrets` with body `{"name", "text", "type": "secret_text"}`. There is no separate update call. It works "by creating a new version with that secret".
- Remove: `DELETE /accounts/{account_id}/workers/scripts/{script}/secrets/{name}`, which also creates a new version.
- Several at once: `PATCH …/secrets-bulk`.
- List Workers: `GET /accounts/{account_id}/workers/scripts` (`result[].id`).
- Permission: Workers Scripts Write to change secrets. Workers Scripts Read is enough to list.
- Not stated in the docs: how fast a new version takes over live traffic.
- Related: ADR-035, MEM-001.
