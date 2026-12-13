# host

The engines on an operator's VPS ([ADR-045](../../governance/adrs/ADR-045-engine-host-on-the-vps-for-heavy-compute.md), [DEC-068](../../governance/decisions/DEC-068-heavy-compute-on-the-vps-while-on-workers-free.md)). While a Cloudflare account is on the Workers Free plan (about 10 ms of CPU per invocation), the APIs and jobs whose catalog version says `"host": "vps"` run here, natively, with no CPU limit. Which ones, and why, is in [MEM-046](../../governance/memory/MEM-046-engine-cpu-measured-in-workerd.md).

- `containers/engine-host/` (`fnchain-engine-host`): a Rust HTTP server on `127.0.0.1:8082`, in `packages/evm/containers/docker-compose.yml`.
  - `GET /health`.
  - `POST /internal/call`: the contract of a Worker's `/internal/call` (headers `X-Fnchain-Api-Id` and `X-Fnchain-Api-Version`, `X-Fnchain-Internal` signature, `X-Api-Version` answer, FR-GW-5 errors). A chain Worker forwards the gateway's call here.
  - Every signed route needs the v2 signature (ADR-047): it covers the method, path, body digest, a timestamp (60 s window), a nonce the host accepts once, and every header the host reads (`hostsig::SIGNED_HEADERS`). An unsigned `X-Fnchain-*` header or a repeated one is refused. Refusals are `internal_only` and log `signature_refused` with the reason.
  - `POST /internal/jobs/run`: the compute step of a job. The jobs Worker sends the job input and the upload bytes and writes the result file the host streams back; it keeps D1, R2, credits and raw events. Wire format: `packages/shared/core/src/enginewire.rs`.
  - Nodes: `RPC_<NETWORK>` from the container environment, then the public directory with failover (ADR-042). Compilers: the toolchain container.
  - `fnchain-engine-host bench [runs]` and `cases` time the engines; `scripts/engine-timing.ts` times them over HTTP.
- `engines()` in `containers/engine-host/src/lib.rs` is the one list of domains. Add a domain: one line there, and its error registry to `registries()` in `packages/jobs/workers/jobs/src/host.rs`.

Marking an API: set `"host": "vps"` on its version in `packages/catalog/apis.json` (runtime `worker` or `queue-r2`), run `bun run catalog:build`. The Worker needs `ENGINE_HOST_ORIGIN` (in the deploy config, `deploy/local.json`); without it the Worker runs the API itself.

Tests: `cargo test -p fnchain-engine-host` starts the host on a loopback port and checks every delegated API against its golden vectors over HTTP, the job streams (with an upload and a 20,000-row job), and the signature checks.

Build on the VPS: the source archive holds the root `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` and every package except `web`, `cli`, `sdk-ts`, `design-system` and `admin`. It must include `packages/contracts`: `fnchain-contracts` reads its ABIs and addresses at build time ([ADR-051](../../governance/adrs/ADR-051-contracts-abis-and-idls-in-packages-contracts.md)), and the build fails without it.

Run locally: `INTERNAL_SECRET=dev LISTEN=127.0.0.1:8082 cargo run --release -p fnchain-engine-host`, then `ENGINE_HOST_ORIGIN=http://127.0.0.1:8082` (a loopback `http` origin is allowed) in the Worker's `.dev.vars`.

## Engines and job checks

The host serves the `evm`, `util` and `solana` engines. The render APIs (`multi.chart.render`, `multi.card.pnl`, `multi.flow.render`, `multi.invoice.render`, `multi.receipt.render`, `multi.statement.render`, `solana.card.launch`) are marked `"host": "vps"`: their PNG and PDF output needs far more CPU than the Workers Free plan gives. The Worker forwards the account's white label header with the call.

`POST /internal/jobs/validate` answers the plan (`{units, uploads}`) of a job input. The jobs Worker uses it for a job API whose engine it does not carry (`multi.statement.render`: the util engine would bring the jobs Worker close to the 3 MB compressed limit of the Free plan), then runs the job on the host as usual. A job does not carry the white label perk.

## Limits and Caddy

The host enforces its own limits (`src/limits.rs`, ADR-047); Caddy in front repeats them so an oversized or slow request stops before it reaches the host.

| | Host | Caddy |
|---|---|---|
| `POST /internal/call` body | 1 MiB | `max_size 1MiB` |
| `POST /internal/jobs/validate` body | 2 MiB | `max_size 2MiB` |
| `POST /internal/jobs/run` body | 1 MiB head + 64 MiB uploads | `max_size 66MiB` |
| A read or write that stalls | none: unsigned requests are refused before the body is read (a socket timeout on the listener stopped tiny_http's accept thread, 2026-12-07) | `transport` read and write timeouts |
| Whole body | 30 s (call, plan), 120 s (job run) | `response_header_timeout` 30 s / 150 s |
| Work | call 25 s then `upstream_unavailable`; job stream 15 min then `jobs.run_timeout` | `read_timeout` 60 s between frames (pings every 15 s) |
| Idle keep-alive | closed after 20 s | `keepalive 10s`, so Caddy closes first |

In `/etc/caddy/sites-enabled/containers.YOUR_DOMAIN.caddy`, replace the `handle_path /engine/*` block with this (needs Caddy 2.10 or later for `request_body max_size` and the `timeouts` directive; check with `caddy version`, then `caddy validate --config /etc/caddy/Caddyfile` before `systemctl reload caddy`):

```
handle_path /engine/* {
	@call path /internal/call
	@plan path /internal/jobs/validate
	@run path /internal/jobs/run
	@other not path /internal/call /internal/jobs/validate /internal/jobs/run

	request_body @call {
		max_size 1MiB
	}
	request_body @plan {
		max_size 2MiB
	}
	request_body @run {
		max_size 66MiB
	}
	request_body @other {
		max_size 1KiB
	}
	timeouts {
		read_timeout 20s
		write_timeout 60s
	}

	reverse_proxy @run 127.0.0.1:8082 {
		flush_interval -1
		transport http {
			dial_timeout 3s
			response_header_timeout 150s
			read_timeout 60s
			write_timeout 20s
			keepalive 10s
		}
	}
	reverse_proxy 127.0.0.1:8082 {
		transport http {
			dial_timeout 3s
			response_header_timeout 30s
			read_timeout 30s
			write_timeout 20s
			keepalive 10s
		}
	}
}
```

- `handle_path` strips `/engine`, so the host sees the path the Worker signed; the matchers inside see the stripped path.
- A job run's answer starts only after the host has read the whole body, hence 150 s to the first byte; after that the host sends a frame at least every 15 s, so a 60 s gap means it is gone.
- The `timeouts` directive is per route; the server-wide `servers { timeouts { ... } }` global option would also apply to the other sites on this Caddy (Odoo's websocket), so it is not used.
- On a Caddy older than 2.10, drop the `request_body` and `timeouts` blocks: the host still refuses bodies over its limits (413) and cuts stalled reads.

Rolling deploy of the v2 signature: start the host with `INTERNAL_ACCEPT_V1=1` in `packages/evm/containers/engine-host.env`, deploy the Workers, then remove the line and restart the host (`docker compose ... up -d engine-host`). `legacy_signature` lines in `docker logs` show v1 traffic still arriving.
