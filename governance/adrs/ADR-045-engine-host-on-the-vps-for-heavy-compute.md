# ADR-045 · Engine host on the VPS runs the heavy APIs and jobs

- Status: Accepted
- Date: 2026-12-06
- Builds on: [DEC-068](../decisions/DEC-068-heavy-compute-on-the-vps-while-on-workers-free.md), [DEC-065](../decisions/DEC-065-container-apis-on-the-vps.md), [ADR-027](ADR-027-api-engine-factory-builder.md), [ADR-042](ADR-042-rpc-resolver-secret-first-public-failover.md), [ADR-015](ADR-015-usage-billing-from-raw-events.md), [ADR-010](ADR-010-catalog-and-config-as-source-of-truth.md)
- Evidence: [MEM-046](../memory/MEM-046-engine-cpu-measured-in-workerd.md), [MEM-045](../memory/MEM-045-workers-free-plan-and-vps-toolchain-deploy.md)

## Context
- The account stays on the Workers Free plan, about 10 ms of CPU per invocation, and `[limits] cpu_ms` is refused (MEM-045). The measurement in MEM-046 shows that six synchronous APIs and all four queued jobs go over that in workerd.
- DEC-068 moves that compute to the founder's VPS. The VPS already runs the toolchain container behind Caddy (DEC-065).
- Billing, keys, credits, R2 and D1 must stay where they are: the VPS must not hold their credentials.

## Decision
1. **One new container, `snapfzz-engine-host`**, in `packages/host/containers/engine-host/`. It is a native Rust HTTP server (tiny_http, a fixed thread pool) that links the domain engines. `engines()` in `lib.rs` is the one list; a new domain is one line.
   - Place: `packages/shared/*` is a workspace glob of crates with no business logic, and a host that links every domain is not that. A domain package `host` owns the VPS runtime of the engines (ADR-019), with `containers/engine-host/` like any container. It is a service in `packages/evm/containers/docker-compose.yml` so it reaches the toolchain by name on the same Docker network.
2. **`POST /internal/call`** is the contract of a Worker's `/internal/call`: `X-Snapfzz-Api-Id` and `X-Snapfzz-Api-Version`, the `X-Snapfzz-Internal` HMAC over method, path, query and body, `X-Api-Version: id@semver`, the FR-GW-5 error shape, the same codes (`internal_only` for a bad signature, `api_not_available`, `api_version_not_found`, `invalid_json`). Handlers get `Ctx` with:
   - nodes: the ADR-042 resolver (`snapfzz_shared_edge::rpc`), unchanged, with a blocking HTTP transport. The secret `RPC_<NETWORK>` is read from the container environment first, then the public directory with failover;
   - tools: the toolchain container (`TOOLCHAIN_ORIGIN`, default `http://toolchain:8080`), signed.
3. **`POST /internal/jobs/run`** runs the compute step of a job. The wire format is `snapfzz_shared_core::enginewire`:
   - request body: the head (API, version, input, upload sizes) with a length prefix, then the bytes of each upload. The signature covers the head, so the job, the input and the sizes cannot be changed in a replay. The host reads the head, checks the signature, then reads the uploads (at most 64 MiB, `MAX_UPLOAD_BYTES`) into memory, because a response cannot start while a request is still being read;
   - response body: frames. The result file is sent as the job writes it (`Create`, `Data` up to 256 KiB each, `Finish`), `Progress`, a `Ping` every 15 seconds (Cloudflare closes a response that stays silent for 100 seconds), and the end is `Summary` or `Error` with the status and body a Worker would have sent. Nothing is buffered on the way out.
   - The jobs Worker keeps D1, R2, credits and raw events. It reads the uploads from R2 and streams them to the host, writes the frames into its own `R2Io` (the same multipart writer a local run uses), and settles the job as before. The host holds no R2, D1 or billing credential.
4. **The catalog decides.** A version entry in `packages/catalog/apis.json` can carry `"host": "vps"`. `packages/catalog/scripts/build.ts` accepts only `vps`, and only for runtime `worker` or `queue-r2` (a container already runs on the VPS). `snapfzz_shared_core::catalog::Catalog::host_of(id, major)` reads it. Nothing else lists the heavy APIs.
5. **Delegation in Workers.**
   - A domain Worker (`serve::route`) reads the signed gateway call, and when the catalog says `vps` and `ENGINE_HOST_ORIGIN` is set, forwards the same bytes to `{origin}/internal/call`, signed again with `INTERNAL_SECRET`, and relays status and body. A refusal of our signature (401/403), a non-JSON answer, a timeout (25 s) or a connection error is `upstream_unavailable`: registered, retryable, a generic message to the client, the detail in the log.
   - The jobs Worker runs the job on the host the same way when its version is `vps` and the origin is set. An error code the host sends is looked up in the registries (platform, jobs, evm); an unknown code is `upstream_unavailable`. A retryable error requeues the job with the existing delays; any other failure releases the credits.
   - `ENGINE_HOST_ORIGIN` unset means the Worker runs the API itself. Local runs, tests and `dev:stack` leave it unset; `deploy/production.json` sets it to `https://containers.snapfzz.com/engine`; moving back to a paid plan is clearing the var.
   - A failed call never costs credits: the gateway commits on 2xx and releases otherwise (FR-CR-2), and a failed job releases its reservation (`finish_err`).
6. **Network.** The host listens on `127.0.0.1:8082`. Caddy serves `/engine/*` of `containers.snapfzz.com` and strips the prefix, so the signed path (`/internal/call`, `/internal/jobs/run`) is the one the host sees. No new DNS record. Hardening is the toolchain's: `read_only`, `cap_drop: [ALL]`, `no-new-privileges`, `mem_limit: 2g`, `pids_limit: 256`, plus `cpus: 2.0`, a healthcheck, and a non-root user.
7. **Tests stay offline.** `verify_vectors(&engine())` still runs the engine directly. `packages/host/containers/engine-host/tests/host.rs` starts the host in-process on a loopback port and checks, over HTTP, that every vector (without recorded node or tool answers) of every API the catalog puts on the host gets the golden output or error code, that jobs stream the golden result files (including an upload and a 20,000-row job), and that unsigned, tampered and short requests are refused.
8. **Measuring.** `snapfzz-engine-host bench` times every vector and inputs near the documented limits natively; `snapfzz-engine-host cases` writes them as JSON; `scripts/engine-timing.ts` times them over HTTP against `wrangler dev` or the host. Re-run both when an API changes or the plan changes (MEM-046 has the method and the factor).

## Consequences
- Heavy APIs get a native speed (4 to 9 times faster than workerd) with no CPU limit, at the cost of one more hop (about 30 to 60 ms through Cloudflare and Caddy) and a dependency on the VPS. When the VPS is down these APIs answer `upstream_unavailable`; the rest of the platform is unaffected.
- The host trusts only the internal HMAC. The 60-second skew window applies; the uploads of a job run are not covered by the signature, only their sizes, and travel over TLS.
- A panic in a request answers 500 and leaves the process running (the image is built with `panic = unwind`; the Workers use `abort`).
- The VPS needs the RPC secrets for the networks it serves (`engine-host.env`); without them the public directory serves, as in a Worker.
- Adding a domain: add its `engine()` to `engines()` in the host and its error registry to `registries()` in `packages/jobs/workers/jobs/src/host.rs`.
- A paid plan removes the reason for this but not the capability: clear `ENGINE_HOST_ORIGIN`, or keep it for compute that is cheaper on the VPS.
