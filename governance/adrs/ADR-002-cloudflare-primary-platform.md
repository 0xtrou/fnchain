# ADR-002 · Cloudflare is the primary platform

- Status: Accepted
- Date: 2026-12-03

## Context
The owner already uses Cloudflare Workers. Most catalog APIs are millisecond-scale functions, which fit Workers' pricing (requests + CPU-ms) and global edge. Limits checked in December 2026 (Workers Paid): 128 MB memory per isolate, CPU up to 5 minutes per request (default 30 s), 1 s startup, 64 MiB Worker size, 10,000 subrequests. Containers: up to 4 vCPU / 12 GiB RAM / 20 GB disk per instance. No GPUs.

## Decision
- Sync APIs run on Workers.
- Large inputs and long work use Queues, Workflows and R2.
- Native toolchains (solc, Anchor, Sui Move, Tact/Tolk, ffmpeg, Groth16 prover) run in Cloudflare Containers.
- HTML → PDF/PNG uses Browser Run.
- Storage: D1 (relational), Durable Objects (per-account consistency), KV (key cache), R2 (blobs), Analytics Engine (usage events).
- GPU work (vanity, CREATE2/CREATE3, ZK proving) runs on an external GPU provider, orchestrated from Workers ([ADR-007](ADR-007-async-jobs-and-gpu.md)).

## Consequences
- Design every Worker for the 128 MB / 1 s startup limits: split by chain ([ADR-009](ADR-009-monorepo-layout-chain-modules.md)).
- The zkLogin prover must be measured against the 12 GiB container limit; if it does not fit, it moves to the external pool.
- Re-check limits before relying on them; Cloudflare changes them often.
