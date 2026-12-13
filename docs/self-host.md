# Self-host Fnchain

Fnchain is open-source, source-only software under the [MIT licence](../LICENSE). There is no hosted service, no sales and no support promise: you run it yourself, on your own Cloudflare account and, if you want the heavier engines, your own VPS. Billing is off by default, so every API call on your deployment is free and unmetered ([ADR-054](../governance/adrs/ADR-054-self-hosted-deploy-config-and-billing-off.md)).

This guide covers:

1. [Prerequisites](#1-prerequisites)
2. [Cloudflare setup](#2-cloudflare-setup)
3. [The deploy config](#3-the-deploy-config)
4. [Secrets](#4-secrets)
5. [Deploy](#5-deploy)
6. [The optional VPS engine host](#6-the-optional-vps-engine-host)
7. [Run it locally](#7-run-it-locally)
8. [Turning billing on](#8-turning-billing-on)

## 1. Prerequisites

- [bun](https://bun.sh) 1.4.4.
- Rust stable with the `wasm32-unknown-unknown` target, and `worker-build`:

  ```bash
  rustup target add wasm32-unknown-unknown
  cargo install worker-build
  ```

- A Cloudflare account and a domain on it (a zone). This guide writes it as `YOUR_DOMAIN`, the token `deploy/example.json` uses.
- An API token with Workers Scripts, Workers Routes, D1, Workers KV, R2, Queues and Zone edit permissions, and your account id.

```bash
git clone https://github.com/Snapfzz/fnchain
cd fnchain
bun install
```

## 2. Cloudflare setup

The Workers Free plan works. What it means for Fnchain (Cloudflare docs, checked 2026-12-13, [MEM-065](../governance/memory/MEM-065-workers-free-plan-limits-for-self-hosting.md)):

| Limit on Workers Free | Value | Effect |
|---|---|---|
| CPU per request | 10 ms | The image and document APIs need more: run them on the [VPS engine host](#6-the-optional-vps-engine-host), or move to Workers Paid. |
| Requests | 100,000 a day | Shared by every Worker on the account. |
| Cron triggers | 5 per account | Fnchain uses one (the billing task runner). |
| Durable Objects | SQLite backend only | Fnchain's AccountDO uses SQLite storage. |
| Queues | 10,000 operations a day, 24 h retention | Used by jobs and the usage indexer. |

Create the storage once and note the ids that each command prints:

```bash
bunx wrangler login
bunx wrangler d1 create fnchain-core
bunx wrangler kv namespace create fnchain-keys
bunx wrangler r2 bucket create fnchain-raw
bunx wrangler r2 bucket create fnchain-jobs
```

The queues are created by `wrangler deploy` from each Worker's `wrangler.toml`. If your account refuses that, create them with `bunx wrangler queues create <name>` using the names in `packages/jobs/workers/jobs/wrangler.toml`, `packages/gateway/workers/gateway/wrangler.toml` and `packages/usage/workers/indexer/wrangler.toml`.

## 3. The deploy config

Everything specific to your deployment (hosts, resource ids, settings) lives in one JSON file that is never committed:

```bash
cp deploy/example.json deploy/local.json
```

`deploy/local.json` is gitignored. `scripts/deploy.ts` reads it by default; use `--config <path>` or `FNCHAIN_DEPLOY_CONFIG=<path>` for another file.

Fill it in:

| Key | What to put there |
|---|---|
| `zone` | Your Cloudflare zone (your domain), for `scripts/zone.ts` (HTTPS and HSTS settings from `deploy/zone.json`). |
| `billing.enabled` | Leave `false`. See [Turning billing on](#8-turning-billing-on). |
| `d1`, `kv` | The ids from step 2, in place of `<d1-database-id>` and `<kv-namespace-id>`. |
| `workers[].domains`, `web.domains` | The custom domains of each Worker (`api.YOUR_DOMAIN`, `auth.YOUR_DOMAIN`, ...). Replace every `YOUR_DOMAIN` with your domain; you may pick other host names. |
| `workers[].vars` | Origins such as `WEB_ORIGIN`, `OAUTH_ISSUER`, `MCP_RESOURCE`, `API_ORIGIN`, `BILLING_ORIGIN`; `EMAIL_FROM` for sign-in emails; `ENGINE_HOST_ORIGIN` and `EVM_CONTAINERS_ORIGIN` if you run the VPS host (empty: off). |
| `web.vars` | `FNCHAIN_*_ORIGIN` for the web app at run time, and the public build settings below. |

Public settings of the web app (`web.vars`, inlined at build time):

| Var | Value | Meaning |
|---|---|---|
| `NEXT_PUBLIC_FNCHAIN_SITE_URL` | required | Canonical origin of the public pages, such as `https://YOUR_DOMAIN`. |
| `NEXT_PUBLIC_FNCHAIN_PLATFORM_URL` | required | Origin of the signed-in console (it may equal the site origin). |
| `NEXT_PUBLIC_FNCHAIN_API_URL` | required | API origin shown in the docs. |
| `NEXT_PUBLIC_FNCHAIN_MCP_URL` | required | MCP server URL shown in the docs. |
| `NEXT_PUBLIC_FNCHAIN_STATUS_URL` | empty | A public status page. Empty: no Status link anywhere. |
| `NEXT_PUBLIC_TURNSTILE_SITE_KEY` | empty | Cloudflare Turnstile on the sign-in forms. Empty: no widget. |
| `NEXT_PUBLIC_POSTHOG_KEY` | empty | Product analytics. Empty: analytics is off, no script loads and no cookie notice shows. |

`NEXT_PUBLIC_FNCHAIN_BILLING` is set by `scripts/deploy.ts` from `billing.enabled`; don't set it by hand.

## 4. Secrets

Secrets are never stored in the config or the repository.

- **Platform secrets** (`INTERNAL_SECRET`, `SESSION_SECRET`, `KEY_PEPPER`, `FEEDBACK_SECRET`, `FNCHAIN_ADMIN_TOKEN`, `SECURITY_INGEST_SECRET`, `CLIENT_IP_SECRET`) are generated by `scripts/deploy.ts` on the first deploy and written to `.deploy/secrets.json` (gitignored, mode 600). Keep a copy in a password manager. `KEY_PEPPER` can never be rotated: every API key hash depends on it. Rotate another one with `bun scripts/deploy.ts rotate <NAME>`.
- **From your environment** (`from_env` in the config): `FNCHAIN_RESEND_API_KEY` becomes the auth Worker's `EMAIL_API_KEY` for sign-in emails. Without it, email sign-in links are not sent.
- **Optional, set by you** (`provided` in the config) with `bunx wrangler secret put <NAME> --name <worker>`: Google, Apple and X sign-in (`GOOGLE_CLIENT_ID`, ...), `TURNSTILE_SECRET_KEY`, private RPC endpoints (`RPC_EVM_<chain id>`, `BUNDLER_EVM_<chain id>`). Without RPC secrets the chain Workers use the public endpoints in `packages/catalog/rpc`.

`scripts/deploy.ts` lists every secret a Worker is still missing at the end of a deploy.

## 5. Deploy

```bash
export CLOUDFLARE_API_TOKEN=...
export CLOUDFLARE_ACCOUNT_ID=...
bun scripts/deploy.ts
```

This builds every Worker, applies the D1 migrations, sets the R2 lifecycle rules, sets the missing secrets, deploys every Worker with its custom domains, then builds and deploys the web app. Other commands:

```bash
bun scripts/deploy.ts migrate                   # D1 migrations only
bun scripts/deploy.ts secrets                   # missing secrets only
bun scripts/deploy.ts fnchain-gateway-gateway   # one Worker
bun scripts/deploy.ts --config deploy/staging.json
bun scripts/zone.ts apply                       # HTTPS and HSTS settings on your zone
```

`scripts/deploy.ts` stops before building anything while the config still holds `YOUR_DOMAIN`, a `<placeholder>` or an empty required origin, and lists each one. Fill them in and run it again.

Check it: `GET /health` on your API origin, then open your site, sign in, create an API key on `/app/keys` and call an API:

```bash
export FNCHAIN_API_ORIGIN=https://api.YOUR_DOMAIN   # your API origin
curl -s "$FNCHAIN_API_ORIGIN/v1/evm/calldata/encode" \
  -H "Authorization: Bearer fnchain_live_..." \
  -H "Content-Type: application/json" \
  -d '{"signature":"transfer(address,uint256)","args":["0x000000000000000000000000000000000000dEaD","1000"]}'
```

The admin console in `packages/admin` (an Odoo addon) is optional and not needed to run Fnchain.

## 6. The optional VPS engine host

The image and document APIs (`multi.chart.render`, `multi.card.pnl`, `multi.flow.render`, `multi.invoice.render`, `multi.receipt.render`, `multi.statement.render`, `solana.card.launch`) and some EVM engines need more CPU than Workers Free gives. Their catalog versions say `"host": "vps"`, and the Workers forward them to an engine host you run ([`packages/host`](../packages/host/README.md)):

1. On a Linux VPS with Docker, build and start the containers from `packages/evm/containers/docker-compose.yml`. They read `INTERNAL_SECRET` (the value in your `.deploy/secrets.json`) from an env file.
2. Put a TLS reverse proxy (the original deployment used Caddy) in front of it on a host of yours (for example `containers.YOUR_DOMAIN`), routing `/engine/*` to the engine host on `127.0.0.1:8082`. The host's own limits are in `packages/host/README.md`.
3. Set `ENGINE_HOST_ORIGIN` (`https://containers.YOUR_DOMAIN/engine`) and, for the EVM toolchain, `EVM_CONTAINERS_ORIGIN` in the deploy config, and redeploy the chain and jobs Workers.

Without `ENGINE_HOST_ORIGIN`, the Workers run those APIs themselves. That works on Workers Paid; on Workers Free the heavier calls can be cut off at 10 ms of CPU.

## 7. Run it locally

The whole stack runs on your machine with a local D1, dev sign-in and no Cloudflare account:

```bash
bun scripts/dev.ts            # every Worker and the web app; Ctrl-C stops it
bun scripts/dev.ts --detach   # leave it running
bun scripts/dev.ts stop
bun scripts/dev.ts --no-web   # only the Workers
```

The web app is on `http://localhost:3000`. State lives in `.dev-state/` (gitignored). For the web app alone with in-memory fixtures, copy `packages/web/.env.example` to `packages/web/.env.local` (it sets `FNCHAIN_MOCK=1`) and run `bun run --filter @fnchain/web dev`.

Tests:

```bash
cargo test --workspace
bun run --filter '*' test
bun run gate     # the full release gate
```

## 8. Turning billing on

The commercial code (credits, the three plans, Polar checkout, benefits, draws, the free jackpot and top-ups) stays in the repository, off. Set `"billing": { "enabled": true }` in the deploy config and redeploy to turn it on. Then:

- the billing Worker accepts checkout, top-ups, plan changes, benefits, draws and jackpot spins (with billing off they answer `billing.disabled`);
- the AccountDO meters every call against credits, and a call without credits answers `insufficient_credits`;
- the web shows pricing, checkout, the billing pages and the jackpot.

You need your own [Polar](https://polar.sh) organization: run `bun scripts/polar-setup.ts` to create the products (it writes their ids into your deploy config), and set `FNCHAIN_POLAR_API_KEY` and the webhook secret. Taking payments is your responsibility, including your payment provider's terms.
