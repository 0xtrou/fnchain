# DEC-036 · The web app lives on snapfzz.com

- Status: Decided
- Date: 2026-12-05
- Decided by: founder
- Supersedes: DEC-034 (the `platform.snapfzz.com` row only)
- Depends on: DEC-034

## Decision
The landing page is the marketing part of `packages/web`, not the iPhone app site in `0xtrou/snapfzz-landing`. The founder chose to move the whole web app (site, dashboard, docs) to the apex domain: "Chuyển web sang snapfzz.com".

- `snapfzz.com` is the web origin (`WEB_ORIGIN`, `SNAPFZZ_WEB_ORIGIN`). Sign-in links, CORS and error docs (`https://snapfzz.com/docs/errors/<code>`) use it.
- `www.snapfzz.com` and `platform.snapfzz.com` stay attached to `snapfzz-web-web`. Its middleware answers them with a 301 to the same path on `snapfzz.com` (`SNAPFZZ_REDIRECT_HOSTS`).
- The `snapfzz-landing` Worker that served the iPhone app site on the apex was removed. That site's repository keeps its Cloudflare setup in case it is published on another host.
- API, auth, billing, usage and MCP hostnames are unchanged.

## Consequences
- Error responses already returned by the API carried `platform.snapfzz.com` docs links. Those still work through the redirect.
