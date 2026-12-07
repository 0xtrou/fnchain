# MEM-058 · Share images are static assets, never drawn by the Worker

- Date: 2026-12-07.
- Source: production `og:image` URLs fetched on 2026-12-07 (503 `text/plain` on `/catalog`, `/docs/api/evm`, `/legal/terms`; `/jackpot` reported 503 by the founder; `exceededCpu` in the Worker logs); `opennextjs-cloudflare build` and `wrangler dev` of `packages/web` before and after the change; `@opennextjs/cloudflare` 1.20.20 `dist/api/config.js`; developers.cloudflare.com/workers/static-assets/headers.
- Related: MEM-057 (its share-card fact is superseded here), MEM-056, MEM-045, DEC-037.

## What happened
- After PR #29 every marketing route had an `opengraph-image.tsx`. `next build` prerendered them (`○`/`●` in the build output) and OpenNext put the PNGs in `.open-next/cache/<build>/route-cache/APP_ROUTE/...`.
- `open-next.config.ts` is `defineCloudflareConfig()` with no `incrementalCache`. OpenNext then uses the **dummy** incremental cache (`resolveIncrementalCache(value = "dummy")`): `.open-next/cache` is never deployed or read, so every prerendered route is rendered again by the Worker on each request. Drawing a card (satori and resvg) takes far more than the 10 ms CPU of Workers Free, so requests ended `exceededCpu` and answered 503 or 500. Some answered 200 by luck of CPU enforcement, which made it look route-specific. Query strings, `dynamicParams` and the platform-host rewrite were not the cause.
- All marketing pages are dynamic (`ƒ`) anyway, so the dummy cache only cost the image routes.

## Rule
- No share image is drawn at request time. `packages/web/scripts/build-og.ts` (`bun run og:build`, part of the web `build` script that `opennextjs-cloudflare build` runs) draws every card with `lib/og.tsx` and `lib/og-jackpot.tsx` into `public/og/` (gitignored): 305 PNGs, about 19 MB, about 5 s. OpenNext copies `public/` into `.open-next/assets`, and Workers static assets serve `/og/*` before the Worker runs, on both hosts (no middleware, no CPU).
- `lib/seo/og-images.ts` lists the images (fixed pages, chain pages, every catalog API, every error code, legal pages) and builds each page's `openGraph.images` and `twitter.images` through `pageMetadata`: absolute URL on the page's host (`/jackpot` → `https://platform.snapfzz.com/og/jackpot.png`), 1200x630, alt, `?v=` version from the card data and `OG_STYLE`. Raise `OG_STYLE` when the drawing code changes.
- `public/_headers` gives `/og/*` `Cache-Control: public, max-age=31536000, immutable`; wrangler reports "Parsed 1 valid header rule".
- Blog posts keep their own JPGs; a post without one shows the blog card.
- Never add an `opengraph-image`, `twitter-image`, `icon` or other drawn route to the web app: `tests/seo-og-static.test.ts` fails on one.
- Checked in `wrangler dev` with the production hosts: every page's `og:image` answered 200 `image/png` 1200x630 with the year-long cache, and the Worker's observability showed no span for those requests.
