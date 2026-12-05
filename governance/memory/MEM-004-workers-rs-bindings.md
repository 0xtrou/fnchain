# MEM-004 · What workers-rs supports

- Date: 2026-12-05.
- `worker` crate 0.9.0 (2026-11-11), MSRV 1.91.
- **Native:**
  - Durable Objects with SQLite `sql()` and alarms;
  - D1 (+ Sessions API: `with_session`, `get_bookmark`);
  - KV, R2, Queues;
  - service-binding `Fetcher`;
  - `Ai`, Analytics Engine, `RateLimiter`, cron, Containers.
- **Missing:**
  - Workflows (TS/Python only);
  - Vectorize binding;
  - Basin Pipelines binding. Plan: call it through a `wasm-bindgen` extern, with HTTP ingest as fallback (ADR-015).
- Workers RPC is experimental.
- Never set `strip = true`: it breaks wasm-bindgen.
- Sources: crates.io, docs.rs, developers.cloudflare.com/workers/languages/rust.
- Related: ADR-005, ADR-015.
