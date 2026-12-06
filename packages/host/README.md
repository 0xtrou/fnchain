# host

The engines on the founder's VPS ([ADR-045](../../governance/adrs/ADR-045-engine-host-on-the-vps-for-heavy-compute.md), [DEC-068](../../governance/decisions/DEC-068-heavy-compute-on-the-vps-while-on-workers-free.md)). While the account is on the Workers Free plan (about 10 ms of CPU per invocation), the APIs and jobs whose catalog version says `"host": "vps"` run here, natively, with no CPU limit. Which ones, and why, is in [MEM-046](../../governance/memory/MEM-046-engine-cpu-measured-in-workerd.md).

- `containers/engine-host/` (`snapfzz-engine-host`): a Rust HTTP server on `127.0.0.1:8082`, in `packages/evm/containers/docker-compose.yml`.
  - `GET /health`.
  - `POST /internal/call`: the contract of a Worker's `/internal/call` (headers `X-Snapfzz-Api-Id` and `X-Snapfzz-Api-Version`, `X-Snapfzz-Internal` signature, `X-Api-Version` answer, FR-GW-5 errors). A chain Worker forwards the gateway's call here.
  - `POST /internal/jobs/run`: the compute step of a job. The jobs Worker sends the job input and the upload bytes and writes the result file the host streams back; it keeps D1, R2, credits and raw events. Wire format: `packages/shared/core/src/enginewire.rs`.
  - Nodes: `RPC_<NETWORK>` from the container environment, then the public directory with failover (ADR-042). Compilers: the toolchain container.
  - `snapfzz-engine-host bench [runs]` and `cases` time the engines; `scripts/engine-timing.ts` times them over HTTP.
- `engines()` in `containers/engine-host/src/lib.rs` is the one list of domains. Add a domain: one line there, and its error registry to `registries()` in `packages/jobs/workers/jobs/src/host.rs`.

Marking an API: set `"host": "vps"` on its version in `packages/catalog/apis.json` (runtime `worker` or `queue-r2`), run `bun run catalog:build`. The Worker needs `ENGINE_HOST_ORIGIN` (`deploy/production.json`); without it the Worker runs the API itself.

Tests: `cargo test -p snapfzz-engine-host` starts the host on a loopback port and checks every delegated API against its golden vectors over HTTP, the job streams (with an upload and a 20,000-row job), and the signature checks.

Run locally: `INTERNAL_SECRET=dev LISTEN=127.0.0.1:8082 cargo run --release -p snapfzz-engine-host`, then `ENGINE_HOST_ORIGIN=http://127.0.0.1:8082` (a loopback `http` origin is allowed) in the Worker's `.dev.vars`.

## Engines and job checks

The host serves the `evm`, `util` and `solana` engines. The render APIs (`multi.chart.render`, `multi.card.pnl`, `multi.flow.render`, `multi.invoice.render`, `multi.receipt.render`, `multi.statement.render`, `solana.card.launch`) are marked `"host": "vps"`: their PNG and PDF output needs far more CPU than the Workers Free plan gives. The Worker forwards the account's white label header with the call.

`POST /internal/jobs/validate` answers the plan (`{units, uploads}`) of a job input. The jobs Worker uses it for a job API whose engine it does not carry (`multi.statement.render`: the util engine would bring the jobs Worker close to the 3 MB compressed limit of the Free plan), then runs the job on the host as usual. A job does not carry the white label perk.
