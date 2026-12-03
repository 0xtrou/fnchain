# Learnings

Append-only. Format: `YYYY-MM-DD — fact (source or how measured)`.

- 2026-12-03 — Cloudflare Workers Paid limits: 128 MB memory, CPU up to 5 min (default 30 s), 1 s startup, 64 MiB Worker size, 10,000 subrequests by default. Containers up to 4 vCPU / 12 GiB / 20 GB disk; no GPU. Browser Run (formerly Browser Rendering) has screenshot and PDF quick actions. (Cloudflare docs)
- 2026-12-03 — Uniswap v4 hook addresses must match permission flags in the low 14 bits only; finding a salt for flags alone takes about 16k attempts on average (CPU-cheap). GPU is only needed when combined with leading zeros or vanity patterns.
- 2026-12-03 — Polar's official supported-countries page lists Vietnam for payouts (via Stripe Connect Express); Dodo Payments' payout support for Vietnam was not confirmed from its docs.
- 2026-12-03 — Node 22.6+ runs `.ts` scripts with `--experimental-strip-types` (types only; no enums or namespaces). Repo scripts rely on this, so no `tsx` dependency is needed.
