# web

The marketing site and the signed-in dashboard. Next.js 16 (App Router, TypeScript strict) on Cloudflare Workers through OpenNext. Worker name: `fnchain-web-web`.

## Owns
- Marketing: home, pricing, catalog browser, docs (connect an agent, API reference, errors), blog, legal, sign in.
- Dashboard (`/app`): overview, API keys, usage, billing, perks, draws, account.
- Pay link page (`/pay/[token]`): one-step payment for a person an agent sent. No sign-in.
- Nothing else. All data comes through the console API contract in [`governance/product/design/console-api.md`](../../governance/product/design/console-api.md). The web app never touches D1, KV or Durable Objects.

## Run
```bash
bun install                                   # once, at the repo root
cp packages/web/.env.example packages/web/.env.local
bun run --filter @fnchain/web dev         # http://localhost:3000, FNCHAIN_MOCK=1, no backend needed
```
Sign in with any email. In mock mode the page shows a `dev_link` to click. Try `/pay/demo-topup` and `/pay/demo-upgrade` for the pay link page.

```bash
bun run --filter @fnchain/web typecheck
bun run --filter @fnchain/web lint
bun run --filter @fnchain/web test        # pricing math, mock client
bun run --filter @fnchain/web build
bun run --filter @fnchain/web preview     # OpenNext build, runs on workerd (copy .env.example to .dev.vars first)
```

## Environment
| Variable | Meaning |
|---|---|
| `FNCHAIN_MOCK` | `1` answers every call from in-memory fixtures. Default in the examples. |
| `FNCHAIN_AUTH_ORIGIN`, `FNCHAIN_BILLING_ORIGIN`, `FNCHAIN_READ_ORIGIN` | The Workers, see contract section 1. Used when `FNCHAIN_MOCK` is not `1`. |
| `FNCHAIN_API_ORIGIN` | The public API. Docs only. |
| `FNCHAIN_WEB_ORIGIN` | Origin of the signed-in product (the console host): `/app`, `/account`, sign-in, OAuth consent, payment. Also the mock `dev_link` base. |
| `FNCHAIN_SITE_ORIGIN` | Origin of the public site (the site host). With both set, middleware sends each path to its host (DEC-037). Unset in dev. |
| `NEXT_PUBLIC_POSTHOG_KEY` | PostHog project key (`phc_…`, public). Empty: analytics is off, no script loads and no cookie notice shows. Set it in your deploy config (`deploy/local.json`) to turn analytics on (DEC-073, ADR-054). |
| `NEXT_PUBLIC_POSTHOG_HOST` | PostHog ingest host behind `/ingest` (ADR-050). Default `https://us.i.posthog.com`. |
| `FNCHAIN_NOW` | Optional RFC 3339 time. Pretend it is that moment, to preview the year-end sale before 15 Dec. |

## How it is built
- `lib/api/`: one typed client (`http.ts`) over the auth, billing and read Workers, called from server code only. Errors become `ApiError` (ADR-020 shape); a 401 redirects to sign in. `mock.ts` implements the same `Backend` interface.
- `lib/config.ts`: imports `packages/catalog` and `packages/pricing` JSON. `lib/pricing.ts` computes annual and promotion prices in integer cents. Nothing about prices, credits or odds is hard-coded.
- The docs reference (errors, `llms.txt`, `openapi.json`) renders from `packages/docs/generated`; `scripts/sync-brand.ts` copies the brand marks and those files into `public/` on `dev` and `build`.
- The session token lives in the HTTP-only `fnchain_session` cookie. `middleware.ts` gates `/app/*`.
- Product analytics (DEC-073, ADR-050) lives in `lib/analytics/`: `events.ts` is the only event list, `sanitize.ts` the `before_send` gate, `proxy.ts` the `/ingest` forwarder that `middleware.ts` calls, `client.ts` the consent-gated PostHog client. `components/AnalyticsProvider.tsx` (root layout) sends pageviews and shows the cookie notice. Add an event to `events.ts` before calling `track`.
- Styles are plain CSS in `app/styles/`, using the tokens from `packages/design-system/canvas/site.css`. Light and dark mode, 640 px mobile breakpoint. The draws page is dark in both themes.

## Loading states and motion
- Every data route under `app/app/` and `app/account/` has a `loading.tsx` built from `components/Skeleton.tsx` (and `ShellSkeleton.tsx` for the sidebar frame). A skeleton reuses the real page's layout classes (`page-head`, `card figs`, `card panel`, `tbl`, `cols-auto`, `credit-figs`, `conn`, ...), real headings and static text (painted with `SkInk`), and sized bars for data, so nothing moves when the content arrives. When you change a page's layout, change its `loading.tsx` in the same PR. Client components that load on their own (for example the price quote) use the same primitives.
- `app/app/loading.tsx` and `app/account/loading.tsx` cover the layout fetch (sidebar and account). `app/account/(shell)/` holds the pages so that this loading boundary sits above their layout.
- To see skeletons in mock mode, set `FNCHAIN_MOCK_DELAY_MS=1500` (mock only, see `.env.example`). Use `next build` and `next start` to check client navigation: `next dev` does not prefetch, so it shows the parent skeleton.
- Motion lives in `app/styles/motion.css`: 120 to 250 ms, ease-out, CSS only, no animation library. Everything, including the skeleton shimmer, turns off under `prefers-reduced-motion: reduce`. Do not add a motion that delays content.
