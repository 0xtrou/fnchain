# MEM-059 · Marketing pages are prerendered and served by the static assets incremental cache

- Date: 2026-12-07.
- Source: `next build`, `opennextjs-cloudflare build` and `wrangler dev` of `packages/web` before and after the change (production hosts as vars); `@opennextjs/cloudflare` 1.20.20 `dist/api/overrides/incremental-cache/static-assets-incremental-cache.js` and `dist/cli/commands/populate-cache.js`; Cloudflare analytics (`exceededResources` on `snapfzz-web-web`).
- Related: MEM-058 (the dummy cache), MEM-056, MEM-045, DEC-037.

## What happened
- `open-next.config.ts` was `defineCloudflareConfig()`: OpenNext's dummy incremental cache never reads what `next build` prerenders, so every page was rendered per request.
- On top of that every marketing route was dynamic (`ƒ`) by our own code, three causes in `app/(marketing)/layout.tsx` and `lib/sale.ts`:
  1. the layout read the session with `cookies()` (`SiteNav signedIn`);
  2. `currentSale()` called `await connection()` to read the clock per request (sale banner, home plan cards, pricing hero);
  3. `/jackpot` sits in the same group (kept dynamic on purpose, it reads the session).
  Nothing else read `headers()`, `searchParams` or `force-dynamic`. The consent banner was already client side (`AnalyticsProvider`), and the root layout only reads `NEXT_PUBLIC_*` vars, which `scripts/deploy.ts` passes to the build.

## Rule
- Marketing pages are plain static: `○` or `●` in the `next build` table. Nothing under `app/(marketing)` (except `jackpot/`) or the root layout may read the request, import `next/headers`, `lib/api`, call `connection()`, set `revalidate` or `force-dynamic`, or read `searchParams`. `tests/static-marketing.test.ts` fails on it (source walk through imports, plus the build's `prerender-manifest.json` when a build exists).
- Per-visitor parts run in the browser after load, with a server render that is the same for everyone:
  - sign-in state: `SiteNav` reads the hint cookie `snapfzz_signed_in=1` (not HttpOnly, no token). The middleware sets it when `snapfzz_session` is there and clears it when it is not; logout clears both. First render says "signed out", the next shows the real state;
  - sale: `lib/sale.ts` `saleVariants()` puts every promotion window and its prices into the page; `lib/use-sale.ts` picks the live one from the visitor's clock (`useSyncExternalStore`), so a sale starts and ends on time without a deploy. The pricing countdown also runs on the visitor's clock. The FAQ and JSON-LD text of `/pricing` show the promotion live at build time;
  - consent banner: unchanged, client side.
- Cache: `open-next.config.ts` sets `incrementalCache: staticAssetsIncrementalCache`. It reads `.open-next/cache` copied into the Worker's static assets under `cdn-cgi/_next_cache` (only the Worker can read that path). No KV, R2, D1, queue or Durable Object, no writes, nothing paid, nothing to bind. `bun scripts/populate-cache.ts` does the copy; `scripts/deploy.ts` runs it after `opennextjs-cloudflare build` (it runs `wrangler deploy` itself, which skips OpenNext's own populate step). `opennextjs-cloudflare deploy` and `preview` do it on their own.
- The four dynamic-segment pages (`blog/[slug]`, `docs/api/[id]`, `docs/errors/[code]`, `legal/[doc]`) have `dynamicParams = false`: an unknown id is a 404, never a render (a render would try to write the cache and fail).

## Why this cache
- Options in 1.20.x: static assets (read-only), KV, R2 (each with tag cache and queue for ISR), or none. Static assets is the only one with no binding, no write and no cost, and every marketing page is fully static, so it is enough.
- The Worker still runs for each page (the edge guard, the host redirects, `/ingest` and the platform host all live in the middleware, and a prerendered file served straight from assets would skip them). The Worker's job per page is now: guard, then one internal fetch of the prerendered entry from `ASSETS`.

## Limits and trade-offs
- Content changes only on a deploy: blog, docs, catalog, error codes, pricing text, the catalog `live from` dates (`isLive` is evaluated at build) and the `/pricing` FAQ text. A sale still switches on time in the visible UI, but its FAQ entry and structured data wait for the next deploy.
- No ISR: a page cannot use `revalidate`, `revalidateTag`, `revalidatePath` or `unstable_cache` with this cache (writes fail). Move to KV or R2 plus a tag cache and queue if that is ever needed.
- The hint cookie is host-only like the session cookie, so a visitor signed in on `platform.snapfzz.com` still sees "Sign in" on `snapfzz.com` (as before; the site never saw the session). It is a label, not an authorisation: `/app` and `/account` still check the real cookie.
- `.open-next/assets/cdn-cgi/_next_cache` adds about 330 files and 44 MB to the assets upload (limit on Free: 20,000 files, 25 MiB each).
- Measured in `wrangler dev` (local workerd, warm, 20 requests each of `/`, `/pricing`, `/docs/api/evm.tx.decode`): Worker span 7.9 ms average (15 ms max) before, 3.8 ms (5 ms max) after; curl total 10 to 12 ms before, about 7 ms after; every page answers `x-nextjs-cache: HIT`. Local timing is wall time on a fast machine, not Cloudflare CPU time.
