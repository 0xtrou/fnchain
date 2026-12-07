# ADR-047 · Engine host requests: a v2 signature over every header the host reads, single use, and enforced limits

- Status: Accepted
- Date: 2026-12-07
- Depends on: ADR-045, ADR-042, MEM-047

## Context
Workers forward heavy calls and jobs to the engine host on the VPS (ADR-045) with the Worker-to-Worker signature `X-Snapfzz-Internal: <ts>.<hmac>` (`snapfzz_shared_core::internal`). It covers the method, path, query and body digest, but not the headers that change what the host does (`X-Snapfzz-Api-Id`, `X-Snapfzz-Api-Version`, `X-Snapfzz-White-Label`), and the same request can be sent again for 60 seconds. TLS protects the path today, but a request captured anywhere between Cloudflare and the host could be changed (white label on, another API) or replayed (MEM-047 findings 4 and 7). The host also had no read or work timeouts of its own: tiny_http has no socket timeout setting, and a slow body or a long call held one of `HOST_THREADS` threads.

## Decision
- **v2 signature, host path only.** `snapfzz_shared_core::hostsig`: `X-Snapfzz-Internal: v2.<ts>.<nonce>.<hex hmac>` over `snapfzz-host-v2`, ts, nonce, method, path, query, SHA-256 of the body, then each header of `SIGNED_HEADERS` (`x-snapfzz-api-id`, `x-snapfzz-api-version`, `x-snapfzz-white-label`, `x-request-id`) as `name=value` or as absent. Same secret (`INTERNAL_SECRET`) and the same 60 s window. Worker-to-Worker calls and the toolchain keep v1.
- **Fail closed on headers.** The host refuses a request with an `X-Snapfzz-*` header outside the list, or with a signed header (or the signature) twice. A header the host starts to read must first be added to `SIGNED_HEADERS`, which changes the signature on both sides.
- **Single use.** A random 16-byte nonce per request (`edge::random`); the host keeps the nonce of every request whose signature checked until its timestamp leaves the window (`replay.rs`, at most 100,000, refusing new requests rather than forgetting live nonces). One host process serves the VPS, so memory is enough.
- **Senders.** `snapfzz_shared_edge::host::signed_headers` builds the headers for `POST /internal/call` (chain, util and solana Workers) and the jobs Worker's `POST /internal/jobs/validate` and `/internal/jobs/run`. A job run still signs only its head; the uploads that follow are covered by the sizes in the head and by TLS.
- **Rolling deploy.** `INTERNAL_ACCEPT_V1=1` on the host also accepts a valid v1 signature (logged `legacy_signature`) while the Workers are redeployed; it is off by default and does not weaken v2 checks. Order: host with the switch on, then the Workers, then the host without it.
- **Limits in the host** (`limits.rs`), the same numbers as the Caddy site in front (`packages/host/README.md`): bodies 1 MiB for a call, 2 MiB for a job plan, 1 MiB head plus 64 MiB of uploads for a job run; `SO_RCVTIMEO` 20 s and `SO_SNDTIMEO` 60 s set on the listening socket (Linux copies them to accepted sockets; a test checks it), a whole body within 30 s (call) or 120 s (job); calls run on a fixed pool of `HOST_THREADS` threads and answer `upstream_unavailable` after 25 s or when the pool's queue is full; a job stream ends with `jobs.run_timeout` after 15 minutes (a queue consumer's wall time, MEM-024).

## Consequences
- A captured host request can no longer be replayed or altered; a stolen `INTERNAL_SECRET` is still a full compromise, as before.
- The node health memory (ADR-042) now lives in the call pool threads, which last as long as the process.
- A call stopped at 25 s keeps computing on its pool thread until it ends: work is bounded by the catalog input limits and the fixed pool, not killed.
- `scripts/engine-timing.ts --host` signs v2 to time the host directly.
- New error code `jobs.run_timeout`.
