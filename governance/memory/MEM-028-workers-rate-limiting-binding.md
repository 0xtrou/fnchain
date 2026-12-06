# MEM-028 · Workers Rate Limiting binding

- Date: 2026-12-05.
- Source: developers.cloudflare.com, Workers Rate Limiting binding page, read on this date.
- Related: ADR-002, ADR-015, ADR-026, `packages/shared/edge` (`limit_ip`), `packages/gateway/workers/gateway/wrangler.toml`.

- **Binding:** `[[ratelimits]]` with `name`, `namespace_id` (a positive integer as a string, unique in the account) and `[ratelimits.simple]` `limit` and `period`. `period` is 10 or 60 seconds only. Needs wrangler 4.36 or later. Call: `env.X.limit({ key })` returns `{ success }`; workers-rs has `env.rate_limiter("X")`.
- **Not exact:** counts are per Cloudflare location, eventually consistent, and "approximate and permissive": requests can pass the threshold. Bindings that share a `namespace_id` share counters per key in a location. Cloudflare recommends a Durable Object for a strict global limit.
- **Keys:** the page prefers stable ids (account, key) to addresses. We key on `CF-Connecting-IP` only for traffic that has no account yet: identity lookups for credentials the cache does not know (gateway and MCP, namespace `7101`, 60 per 60 s) and feedback submits (namespace `7102`, 20 per 60 s). Valid keys never touch the limiter, so a busy account is not throttled by its address.
- **Deploy:** `scripts/deploy.ts` copies `[[ratelimits]]` into the generated config unchanged, so `deploy/production.json` needs no entry. The helper lets a call through when the binding is missing (local dev), there is no address, or the binding errors.
- **Not covered:** a flood of requests with a valid-looking key format still costs one KV read each before the limiter. Cloudflare's own rate limiting rules on the zone (WAF) are the layer for volume; none is configured in `deploy/zone.json`.
