# ADR-007 · Async jobs and quoted GPU work

- Status: Accepted
- Date: 2026-12-03

## Context
About a third of the catalog cannot answer within a sync request: big files, native toolchains, browser rendering, GPU.

## Decision
- Job APIs return `202` with a `job_id`; clients poll `GET /v1/jobs/{id}` or receive signed webhooks.
- Large inputs are uploaded to R2 first (`POST /v1/uploads`).
- Execution by runtime: `queue-r2` → Queues + Workflows (chunked); `container` → Cloudflare Containers; `browser-run` → Browser Run; `external-gpu` → external provider.
- GPU jobs are **quoted** first (difficulty-based price + ETA), run only after acceptance, and report back through a signed callback.
- Jobs are idempotent by `Idempotency-Key`; failed jobs are refunded; results expire after 7 days.

## Consequences
- One job model and one status API for every heavy workload.
- GPU provider choice stays open (Q-3) behind a small Rust trait.
