# ADR-050 · First-party analytics: `/ingest` proxy in the web Worker and a consent-gated client

- Status: Accepted
- Date: 2026-12-07
- Depends on: DEC-073, ADR-033, DEC-037 (two hosts), MEM-049

## Context
The founder wants product analytics (DEC-073) on both hosts with as little data as possible. A browser that talks to PostHog directly is blocked by many ad blockers, and a Next.js rewrite to an external host forwards the request's headers, including our HTTP-only `snapfzz_session` cookie. The site is served from two hosts (snapfzz.com and platform.snapfzz.com) by one Worker.

## Decision
- **Proxy.** `middleware.ts` answers `/ingest/*` on every host before the host rules (`lib/analytics/proxy.ts`):
  - `/ingest/static/*` and `/ingest/array/*` go to the assets host, the rest to the ingest host (`NEXT_PUBLIC_POSTHOG_HOST`, default `https://us.i.posthog.com`, https only);
  - only the body, the query and `content-type`, `content-encoding`, `accept`, `user-agent` are forwarded: no cookie, no `Authorization`, no `CF-Connecting-IP` or `X-Forwarded-For`; only `content-type` and cache headers come back, never `Set-Cookie`;
  - GET, POST, HEAD and OPTIONS only; without a project key the path is a 404.
- **Trailing slash.** PostHog posts to `/ingest/e/`. `next.config.ts` sets `skipTrailingSlashRedirect`, and the middleware does the 308 to the path without the slash for every other route, so the site behaves as before.
- **Client.** `components/AnalyticsProvider.tsx` in the root layout covers both hosts. It takes `{ key, uiHost }` from `lib/analytics/settings.ts`, read by name at run time (like the Turnstile key), and imports `posthog-js` dynamically only when there is a key and the visitor has not declined. `api_host` is `/ingest`, `ui_host` the PostHog app host. Pageviews are sent on every App Router path change, not only the first load.
- **Consent model.** One first-party cookie `snapfzz_consent` (`accepted` or `declined`, Domain `snapfzz.com` on our hosts, six months) so the choice holds on both hosts. Before a choice PostHog runs with `persistence: "memory"` and `disable_persistence`; Accept switches to `localStorage+cookie` with `set_config`; Decline, DNT or GPC sends nothing and removes `ph_*` storage.
- **One gate for data.** Every event passes `sanitizeEvent` (`before_send`, `lib/analytics/sanitize.ts`): event allowlist, route classes, URL and path cleaning, declared properties only, email redaction, `$geoip_disable`. Tests in `tests/analytics.test.ts`.
- **Build.** `scripts/deploy.ts` passes the web's `NEXT_PUBLIC_*` vars to the OpenNext build too, so a page rendered at build time sees the key.

## Consequences
- Ad blockers that block third-party analytics hosts do not drop events, and no third-party cookie domain is involved.
- PostHog never receives our cookies or the visitor's IP; it cannot derive a location. If the founder later wants country-level data, that is a new decision.
- CSP needs no change: the sign-in page's `script-src 'self'` already covers `/ingest`, and replay never runs on sign-in pages.
- The edge guard (ADR-033) still runs first for `/ingest`; its signatures do not match PostHog's paths.
- Adding an event means adding it to `events.ts` with its properties; anything else is dropped in the browser.
