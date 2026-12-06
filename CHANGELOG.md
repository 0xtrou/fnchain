# Changelog

One version for the whole Snapfzz app: the Workers, the web app, the console addons and `@snapfzz/cli` (DEC-057, ADR-039). Written by `scripts/release.ts` from the conventional commits since the last `v*` tag.

## 0.1.3 (2026-12-06)

### Features

- **web**: hero balanced like a two-column landing, agent prompt joined to the demo (9dac4f5)
- **web**: simplify approval list and approval card (11798d8)
- **web**: simplify sign-in, consent and device screens (70c13ce)
- **web**: launch video in the home hero, two columns with the text on the left (20e3a15)
- **util**: redraw the fund flow as cards joined by chain-coloured bands (9684af5)
- **util**: the invoice API makes a payment request with a lighter notice and a balanced page (be6d1b1)

### Fixes

- **util**: From and Bill to are two equal cells across the invoice row (f8b6689)
- **util**: the invoice is a standard invoice again, with aligned From and Bill to blocks (25a0242)

## 0.1.2 (2026-12-06)

### Features

- **cli**: jobs list, show --wait, result and cancel for queued APIs (f2c77f0)

### Fixes

- **repo**: the release writes the generated docs at the new version (d046b1b)

### CLI command changes

- jobs.cancel added
- jobs.list added
- jobs.result added
- jobs.show added

## 0.1.1 (2026-12-06)

### Features

- **util**: every generated image and document carries the use notice; legal pages rewritten (d73b7f8)
- **edge**: forward heavy calls and jobs to the engine host (d6f31de)
- **host**: engine host container with call and job-run endpoints (55dff5e)
- **catalog**: add a host flag on versions and mark the heavy evm apis (24f6c8d)
- **util**: invoice, receipt and statement pages as PDFs built in Rust, no Browser Run (b0bcfc4)
- **util**: chart, PnL card, flow diagram, launch card, invoice and receipt APIs (90a9f46)
- **gateway**: white_label perk reaches the Workers; engine gets a PDF port and digest vectors (d2652eb)
- **shared**: rpc resolver with public directory failover (32c36bd)
- **catalog**: rpc provider test with one method map for every API (1effa61)
- **usage**: keep logs 1 year under the account id and add the logs_export perk (306d2d4)
- **pricing**: +5% credits perk and +25% credits reward replace the vanity ones (DEC-067) (79581b4)
- **catalog**: local runtime for the four GPU tools, free in the CLI (DEC-062, ADR-041) (77d7e06)
- **cli**: local salt create2, salt create3 and vanity miners on all CPU cores (0f0e965)
- **docs**: generated reference for the queued EVM APIs and the jobs error codes (1a229f5)
- **web**: the job perks are pickable; live heavy APIs are not on every plan (a303736)
- **gateway**: route queue-r2 APIs to the jobs Worker and serve /v1/jobs and /v1/uploads (1c7bb28)
- **jobs**: jobs domain, queue consumers, results in R2, uploads, credits settled at the end (3f560eb)
- **catalog**: versions for the four queued EVM APIs (f06036c)
- **billing**: priority_queue and monthly_free_calls perks, holds for jobs, no_free reserve (74ff34f)
- **evm**: queued merkle.distribution, lp.optimize, lp.backtest, logs.export with on-chain tests (e103bad)
- **shared**: job APIs in the engine, with in-memory I/O for golden vectors (32b129a)
- **catalog**: public RPC directory split by chain, probe script (DEC-059, DEC-060) (00e6583)
- **catalog**: version the four evm container APIs and put them in the document tier (6cbb094)
- **evm**: compile, decompile, source.verify and storage.diff with vectors from a local anvil chain (6b8f571)
- **gateway**: carry the account's log retention in the raw event (e61b3e3)
- **billing**: logs_30d, x402_no_markup, sla_9999 and dedicated_engineer take effect (86249a3)
- **catalog**: v1 entries for the six pure evm APIs, regenerated docs (267d9b9)
- **evm**: pure APIs vm.execute, bls.aggregate, route.split, contract.diagram, abi.sdk, natspec.docs (3c60dc5)
- **evm**: fee.l2, proof.verify, abi.openapi, aa.userop with anvil-recorded vectors (9fc6232)
- **repo**: list evm RPC_* and BUNDLER_* secret names for production (39c8286)
- **catalog**: add RPC columns for evm fee.l2, proof.verify, abi.openapi, aa.userop (ff3f285)
- **repo**: keep the internal Odoo console out of the app version (DEC-058) (11193ba)
- **repo**: one app version, one release script and changelog (DEC-057, ADR-039) (734e8cf)

### Fixes

- **cli**: write the commands lock one command per line so it stays under 1,000 lines (17df99f)
- **catalog**: flow, receipt and statement read no chain or prices; launch card needs no storage network (72a0807)
- **jobs**: drop the CPU limit setting the Workers Free plan refuses (7891c6c)
- **catalog**: list eth_blockNumber for evm.logs.export in the rpc needs (aa5b76a)
- **gateway**: allow the Idempotency-Key header in CORS (ef12c8a)
- **jobs**: count upload rows as they stream in, so the free-call row limit holds for uploads (d5d5850)
- **evm**: check inline Merkle rows for duplicates at submit (95aa51a)

### CLI command changes

- salt.create2 added
- salt.create3 added
- vanity added
- zk.prove added

## 0.1.0 (2026-12-06)

First public release.

- Platform: gateway, identity, billing (plans, credits, draws, perks), usage, audit logs, feedback, status page and the MCP server, with the first nine EVM APIs.
- Web app at snapfzz.com and platform.snapfzz.com.
- Console: Odoo addons for accounts, orders, sales, revenue, workflows, secrets and sign-in through Cloudflare Access.
- `@snapfzz/cli` 0.1.0 on npm: sign in with a one-time code, find and call APIs, manage keys, connected agents, usage, logs, billing, perks and draws.
