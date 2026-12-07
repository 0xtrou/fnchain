# DEC-074 · Uptime by UptimeRobot; in-house status probe removed

- Status: Decided
- Date: 2026-12-07
- Decided by: founder (2026-12-07)
- Supersedes: DEC-044
- Depends on: ADR-002, MEM-045, MEM-056

## Evidence
- Cloudflare analytics for `snapfzz-web-web` over 7 days: 1,638 of 20,893 requests (7.8%) ended `exceededResources` on the Workers Free plan (10 ms CPU per request).
- In a sample of 100 of those requests, all 100 came from the user-agent `snapfzz-status-probe/1`. It loaded the server-rendered pages `https://snapfzz.com/` and `https://platform.snapfzz.com/signin` once a minute (ADR-030).
- So the probe was the main cause of the web Worker's resource errors, and it reported the errors it caused as outages.

## Decision
- Remove the in-house uptime probe entirely: `packages/status` (core crate, Worker `snapfzz-status-probe`, migration `0500_status.sql`), its D1 database `snapfzz-status`, the host `status.snapfzz.com`, the `/status` page and the landing uptime strip.
- Uptime is checked by **UptimeRobot**: 8 HTTP monitors, every 5 minutes, set up by the agent on 2026-12-07:
  - `https://api.snapfzz.com/health`
  - `https://auth.snapfzz.com/health`
  - `https://billing.snapfzz.com/health`
  - `https://usage.snapfzz.com/health`
  - `https://mcp.snapfzz.com/health`
  - `https://containers.snapfzz.com/engine/health`
  - `https://snapfzz.com/robots.txt`
  - `https://platform.snapfzz.com/robots.txt`
- The public status page is https://stats.uptimerobot.com/xfs3ddVM46. A "Status" link to it, opening in a new tab, goes in the site footer, the console sidebar, the docs (errors page and docs menu), `llms.txt` and `llms-full.txt`, and `snapfzz status` prints it.
- `snapfzz.com/status` stays as a permanent redirect to that page, so old links work.
- How it is built: [ADR-052](../adrs/ADR-052-uptime-by-uptimerobot.md).

## Consequences
- After the merge, delete in Cloudflare: the Worker `snapfzz-status-probe` with its custom domain `status.snapfzz.com` and its Durable Object namespace (`StatusDO`), and the D1 database `snapfzz-status`. The deploy no longer references them.
- The monitors hit light endpoints only, never SSR pages (MEM-056).
- The measured history of the old page (since 2026-12-05) is not carried over.
