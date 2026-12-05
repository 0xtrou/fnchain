# MEM-015 · Running the Workers together locally

- Date: 2026-12-05.
- Source: the MVP build session (gateway, billing, usage, MCP, EVM agents); wrangler 4.171, workers-rs 0.9, Next.js dev.
- Related: `scripts/dev.ts`, `governance/product/design/internal-contracts.md`, ADR-021.

- **Service bindings across separate `wrangler dev` processes failed** ("Network connection lost") when called from Rust through `Fetcher::fetch_request`. One `wrangler dev -c a -c b …` session with a shared `--persist-to` works: service bindings, Durable Objects in another script, D1, KV, Queues and R2 all resolve.
- **Multi-config runs every `[build]` in the primary's directory.** Secondary Rust Workers need a prebuilt `worker-build --release` output and a generated config without `[build]` and with an absolute `main`. `scripts/dev.ts` does this.
- **Only the primary gets a port.** `scripts/dev.ts` makes a small TypeScript router the primary (8780) and runs bun proxies on each contract port (8787–8793) that set `x-gbx-dev-target`.
- **A queue has one consumer.** In the stack, only `gbx-usage-indexer` consumes `gbx-raw-events`.
- **Next.js dev blocks dev resources from other hosts.** Opening the site on `127.0.0.1` while Next.js treats it as `localhost` stopped client components from running (the billing page stuck on "Getting your price…"). `allowedDevOrigins: ["127.0.0.1", "localhost"]` in `packages/web/next.config.ts` fixes it.
- Result on 2026-12-05: `bun run dev:stack` then `bun run test:e2e` gave 17 of 17 passing. A browser run signed in, bought PRO through the dev checkout and saw 20,000,000 credits and the paid order.
