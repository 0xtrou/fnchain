# DEC-043 · HTTPS on every host

- Status: Decided
- Date: 2026-12-05
- Decided by: founder ("Force https redirect trên toàn bộ routes em nhé")
- Supersedes: none
- Depends on: DEC-036, DEC-037

## Decision
Every host on `snapfzz.com` answers only over HTTPS:
- **Redirect.** Cloudflare's Always Use HTTPS is on for the zone, so any plain HTTP request, on any host and path, gets a 301 to the same URL over HTTPS. This covers the site, the console and every API host (`api`, `mcp`, `auth`, `billing`, `usage`, `status`).
- **HSTS.** Responses carry `Strict-Transport-Security: max-age=31536000; includeSubDomains`, and `X-Content-Type-Options: nosniff`. Browsers then go straight to HTTPS for a year. No `preload`: joining the browser preload list is hard to undo and is a separate decision.

The settings live in `deploy/zone.json` and are applied by `bun scripts/zone.ts apply`; `bun scripts/zone.ts` shows any drift.

## Consequences
- Once HSTS is served, no `snapfzz.com` subdomain can be served over plain HTTP for a year, even if the setting is turned off.
- A client that POSTs to an `http://` API URL gets a 301; most HTTP clients do not resend the body on a 301, so the docs show only `https://` URLs.
