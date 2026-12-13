# MEM-065 · Workers Free plan limits that matter for a self-hosted Fnchain

- Date: 2026-12-13.
- Source: Cloudflare docs read 2026-12-13: [Workers limits](https://developers.cloudflare.com/workers/platform/limits/), [Queues pricing](https://developers.cloudflare.com/queues/platform/pricing/), [Durable Objects pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/).
- Related: ADR-054, DEC-079, MEM-001, MEM-045, MEM-046, DEC-068.

## Facts (Workers Free)
- CPU 10 ms per HTTP request; memory 128 MB per isolate; 100,000 requests a day (reset 00:00 UTC); 50 subrequests per request; 5 cron triggers per account; 64 MiB uncompressed Worker size.
- Queues are on Free: 10,000 operations a day, message retention 24 hours (fixed), 10,000 queues per account.
- Durable Objects are on Free with the SQLite storage backend only (the key-value backend needs Workers Paid): 100,000 requests a day, 13,000 GB-s a day, 5 million rows read and 100,000 rows written a day, 5 GB stored. Over a limit, operations fail until the reset.

## What it means
- Fnchain's AccountDO already uses SQLite storage (`packages/billing/workers/account/wrangler.toml`), so it runs on Free. It uses one cron trigger (billing task runner).
- The image and document APIs need far more than 10 ms of CPU (MEM-046): a self-hoster on Free runs them on the VPS engine host (`ENGINE_HOST_ORIGIN`) or moves to Workers Paid. `docs/self-host.md` says so.
- A `[limits] cpu_ms` block is refused on Free (MEM-045), so no `wrangler.toml` sets one.
