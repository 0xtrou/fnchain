# MEM-023 · Limits behind the status probe

- Status: Superseded by MEM-056 (the probe was removed, DEC-074). The platform limits below were true on 2026-12-05.
- Date: 2026-12-05.
- Source: developers.cloudflare.com (D1 limits page modified 2026-11-30, D1 pricing, Workers limits, Durable Objects pricing and migrations, Workers Custom Domains); a local run of `snapfzz-status-probe` with wrangler 4.171.
- Related: ADR-030, DEC-035, MEM-001, MEM-005, MEM-018.

- **D1 Free:** 5,000,000 rows read and 100,000 rows written a day, reset at 00:00 UTC; 10 databases, 500 MB each, 5 GB per account. Writes count `INSERT`, `UPDATE` and `DELETE`, and every index the write touches adds one row.
- **Workers Free:** 100,000 requests a day (error 1027 above it), 10 ms CPU per HTTP request or cron run, 50 subrequests per request, 5 cron triggers per account.
- **Durable Objects on Free:** SQLite-backed only. 100,000 requests (alarms count), 13,000 GB-s, 5 M rows read and 100,000 rows written a day.
- **New Durable Object class with `exports`:** `[exports.Class] type = "durable-object"`, `storage = "sqlite"` plus a `[[durable_objects.bindings]]` entry; no `[[migrations]]`.
- **Same-zone fetch:** a Worker may `fetch()` another Worker on a Custom Domain of the same zone; a route-based Worker needs a service binding. WAF rules of the target host do not run for same-zone subrequests.
- **Local dev:** an alarm that comes due while `wrangler dev` is reloading the Worker (for example because `scripts/dev.ts` rebuilt it) fired only after the reload, so one or more minutes had no run. In production that gap would show as missing checks, which the status view treats as no data.
