# Changelog

One version for the whole Snapfzz app: the Workers, the web app, the console addons and `@snapfzz/cli` (DEC-057, ADR-039). Written by `scripts/release.ts` from the conventional commits since the last `v*` tag.

## 0.1.6 (2026-12-07)

### Features

- **repo**: release --patch and bun.lock in the release commit (#27) (521ccfc)

### Other changes

- remove the in-house status probe, uptime on uptimerobot (#26) (0215d01)

## 0.1.5 (2026-12-07)

### Features

- **contracts**: contracts, abis and idls in packages/contracts (#23) (0373c25)
- **web**: product analytics with consent, first-party proxy and updated privacy terms (#22) (50510bb)
- **billing**: upgrades now with proration, downgrades at the next cycle, refunds and disputes (#20) (bba3344)
- agent-friendly docs, full-text search for agents, mcp and cli fixes (#19) (abb2c08)
- **web**: publisher-style blog with marketing covers and related posts (#10) (92a0845)
- **web**: arcade layout for the free jackpot and new rarity cards for draws (#12) (6564797)
- **web**: show coming soon instead of planned (#11) (9cdc752)

### Fixes

- **host**: keep accepting after an idle spell (#21) (1b19919)
- security follow-ups: free grants per mailbox, host signature v2, host limits (#18) (2b32e8d)
- **web**: blog uses grids only and shows the whole carousel cover (#17) (e20f429)
- **web**: clear react-hooks lint errors failing web ci (#13) (d44ca32)

### CLI command changes

- mcp.request: flag --with-key added
- search: flag --chain added; flag --offset added

## 0.1.4 (2026-12-07)

### Features

- free public jackpot with human and agent pots (DEC-070) (#7) (3359535)
- **identity**: require a turnstile check to start a sign-in or create an account (#6) (9837af2)
- **web**: hero balanced like a two-column landing, agent prompt joined to the demo (d19e7f0)
- **web**: simplify approval list and approval card (8ecfcf3)
- **web**: simplify sign-in, consent and device screens (e21f81a)
- **web**: launch video in the home hero, two columns with the text on the left (b4b125c)
- **util**: redraw the fund flow as cards joined by chain-coloured bands (78d8c3b)
- **cli**: jobs list, show --wait, result and cancel for queued APIs (aff4046)
- **util**: the invoice API makes a payment request with a lighter notice and a balanced page (a2dc997)
- **util**: every generated image and document carries the use notice; legal pages rewritten (ab32080)
- **edge**: forward heavy calls and jobs to the engine host (148f31a)
- **host**: engine host container with call and job-run endpoints (047a4cb)
- **catalog**: add a host flag on versions and mark the heavy evm apis (c0658ae)
- **util**: invoice, receipt and statement pages as PDFs built in Rust, no Browser Run (b084a9f)
- **util**: chart, PnL card, flow diagram, launch card, invoice and receipt APIs (a6094c7)
- **gateway**: white_label perk reaches the Workers; engine gets a PDF port and digest vectors (05b787d)
- **shared**: rpc resolver with public directory failover (4b50a5a)
- **catalog**: rpc provider test with one method map for every API (be6dcd8)
- **usage**: keep logs 1 year under the account id and add the logs_export perk (dee2b7a)
- **pricing**: +5% credits perk and +25% credits reward replace the vanity ones (DEC-067) (8c7db22)
- **catalog**: local runtime for the four GPU tools, free in the CLI (DEC-062, ADR-041) (c891411)
- **cli**: local salt create2, salt create3 and vanity miners on all CPU cores (3ac8e58)
- **docs**: generated reference for the queued EVM APIs and the jobs error codes (ce123a8)
- **web**: the job perks are pickable; live heavy APIs are not on every plan (26c336d)
- **gateway**: route queue-r2 APIs to the jobs Worker and serve /v1/jobs and /v1/uploads (c6292c5)
- **jobs**: jobs domain, queue consumers, results in R2, uploads, credits settled at the end (df6fe73)
- **catalog**: versions for the four queued EVM APIs (138aa5c)
- **billing**: priority_queue and monthly_free_calls perks, holds for jobs, no_free reserve (564a452)
- **evm**: queued merkle.distribution, lp.optimize, lp.backtest, logs.export with on-chain tests (894e5cf)
- **shared**: job APIs in the engine, with in-memory I/O for golden vectors (d6d0b3d)
- **catalog**: public RPC directory split by chain, probe script (DEC-059, DEC-060) (385efec)
- **catalog**: version the four evm container APIs and put them in the document tier (9c9cb89)
- **evm**: compile, decompile, source.verify and storage.diff with vectors from a local anvil chain (f22a788)
- **gateway**: carry the account's log retention in the raw event (2b9e14e)
- **billing**: logs_30d, x402_no_markup, sla_9999 and dedicated_engineer take effect (8374fab)
- **catalog**: v1 entries for the six pure evm APIs, regenerated docs (cd35bd5)
- **evm**: pure APIs vm.execute, bls.aggregate, route.split, contract.diagram, abi.sdk, natspec.docs (705d93d)
- **evm**: fee.l2, proof.verify, abi.openapi, aa.userop with anvil-recorded vectors (f4aca58)
- **repo**: list evm RPC_* and BUNDLER_* secret names for production (99b0896)
- **catalog**: add RPC columns for evm fee.l2, proof.verify, abi.openapi, aa.userop (c403579)
- **repo**: keep the internal Odoo console out of the app version (DEC-058) (e202527)
- **repo**: one app version, one release script and changelog (DEC-057, ADR-039) (8e13ad8)
- **web**: Product Hunt badge in the home hero (de63e65)
- **web**: show the agent terminal demo in the home hero (e1564b4)
- **admin**: grouped app menu, no discuss or chat in the console (DEC-055) (a2395d8)
- **web**: link the business x account @_solo_engineer (DEC-054) (079e52f)
- **admin**: sign in to odoo with the access login, snapfzz logo on the console (DEC-053) (68f02c9)
- **billing**: send account events to the odoo console webhook (DEC-053) (7c5d7f3)
- **cli**: sign in with a one-time code by default (4aad800)
- **web**: enter a cli sign-in code at /device (31dbc19)
- **identity**: device authorization grant for the cli (rfc 8628) (0577a51)
- **billing**: serve /v1/admin/accounts for the odoo backfill (0a142e6)
- **admin**: serve odoo at console.snapfzz.com through caddy (b6e003c)
- **cli**: commands lock, release script, generated reference and e2e on the local stack (087d899)
- **cli**: pixel logo, hardening, doc cache and streamed logs and batch calls (a4f4615)
- **cli**: snapfzz cli with os credential store, approvals and branded tui (88ebecb)
- **web**: approvals page for changes asked from the snapfzz cli (9d417e9)
- **identity**: console scope for the snapfzz cli and approvals on the website (2f564ee)
- **admin**: snapfzz_secrets addon to check and set worker secrets via cloudflare (31a963e)
- **web**: step-based setup pages, a page per chain, no sticky docs sidebars (37439af)
- **web**: every data table on DataTable per the gumpbox-design table rule (bb1acc9)
- **web**: sortable, filterable, paged tables per the gumpbox-design table rule (c3e15cb)
- **web**: full-text docs search over pages, apis and error codes (26e7b51)
- **web**: account menu on the account bar instead of a sidebar link (4635341)
- **web**: copyable install prompt for agents, api reference by chain (ab9a9dc)
- **admin**: manage security bans, watch events and settings in odoo (b43b502)
- **web**: security guard in middleware and site-wide security headers (ebfc3f6)
- **status**: security guard on the status probe (15076d3)
- **usage**: security guard on the usage read worker (d98829e)
- **billing**: security guard on billing, polar webhook exempt (7392457)
- **identity**: security guard first, refuse banned emails and accounts at sign-in (9870a76)
- **agents**: security guard first and own key-miss limit on mcp (f2d4e41)
- **gateway**: security guard first, admin security routes, own key-miss limit (0234863)
- **security**: security domain with guard, bans, events and admin worker (adr-033) (6228940)
- **web**: mcpfs option on the docs and connected apps pages (cfd7de2)
- **agents**: mcp resources, templates and the snapfzz skill for mcpfs (d1e9b35)
- **agents**: register unknown_uri and invalid_cursor errors (daa781b)
- **billing**: monthly free-call perks not pickable until granted (dec-051) (eb9f6a8)
- **web**: green for success and a full status palette for network status ui (0f5fca1)
- **billing**: no overage, calls stop when credits run out (dec-050) (3913d38)
- **billing**: subscribe the polar webhook to order.refunded (d2955a5)
- **billing**: calmer polar copy, description and note no longer repeat (01331d8)
- **identity**: bind social sign-in links to the browser too (2914571)
- **identity**: sign-in links work only in the browser that asked for them (5478f96)
- **billing**: snapfzz logo on polar emails, checkout and portal (dd33398)
- **billing**: warmer polar product copy and thank-you notes in purchase emails (57c4eb4)
- **repo**: let LLM crawlers read public pages (DEC-047) (08b589c)
- **usage**: audit objects under the account slug and kept (DEC-046) (ba971f1)
- **usage**: add the audit log core, migration 0202 and error pages (ADR-031) (8cfb3d8)
- **web**: Logs page and request detail with filters, sort and cursor paging (ADR-031) (89f758b)
- **shared**: request and response record with redaction for the audit log (ADR-031) (68f2011)
- **usage**: audit log index, R2 objects and GET /v1/logs (ADR-031) (99463e5)
- **gateway**: put the redacted exchange into the raw event (ADR-031) (f7eb4e5)
- **web**: Feedback page with tickets as messenger conversations (ADR-032) (1a9f576)
- **admin**: feedback tickets in Odoo with Reply and Close (ADR-032) (a6ab788)
- **feedback**: tickets with a conversation and team replies (ADR-032) (254b624)
- **web**: full-bleed sections on phones (3ba3f60)
- **web**: agent demo as a looping agent TUI with replay (8aa7369)
- **web**: live agent demo on the home page (6f059e1)
- **web**: landing page copy in a sharper marketing voice (89ab59e)
- **web**: restore the CLI tab on the docs page (0e73d6b)
- **web**: bigger classic gacha cards shared by draws and perks (44ccfa5)
- **web**: status page, landing uptime strip and footer link (DEC-044) (1fcad4d)
- **status**: uptime probe worker and status API (ADR-030, DEC-044) (781e5d5)
- **repo**: zone settings for HTTPS on every host (DEC-043) (27146d2)
- **web**: metadata, sitemap, robots, JSON-LD and OG images (7a3261a)
- **web**: show credits at USD 0.01 with up to three decimals (e441597)
- **pricing**: one credit is USD 0.01, stored as integer millicredits (088d11a)
- **web**: chains section, true API counts and a live demo on the home page (edc0e2f)
- **web**: rework perks and draws with motion and rarity effects (4c2b8dc)
- **web**: sharper hero copy on the home page (fb1eaef)
- **web**: rename the product to Snapfzz (DEC-041) (2cfb4ad)
- **web**: full-screen sheets on phones, Snapfzz logo in the payment sheet (64bf0ee)
- **web**: centered sheets, lit payment sheet, account footer, 4K scaling (ba250e1)
- **web**: motions and loading skeletons (b3dd064)
- **web**: forms with a submit button open in a sheet; pages show only the button (3df00d7)
- **billing**: AccountDO in its own Worker snapfzz-billing-account (ADR-028) (6b8a12b)
- **repo**: review follow-ups: AccountDO in its own Worker (ADR-028), key TTL 300 s, raw events kept 400 days (DEC-040) (33686c9)
- **catalog**: infrastructure wording, airdrop becomes Merkle distribution, no /v1/crypto routes (DEC-039) (7996f0b)
- **identity**: sign in with Google, Apple and X (1e34dcd)
- **identity**: passkey sign-in and management (WebAuthn, ES256) (074f5ff)
- **billing**: Polar products, discounts and webhook for Snapfzz from pricing config (FR-BL-1) (aca019e)
- **web**: center the sign-in card on the screen (fba2973)
- **web**: Google, Apple, X and passkey sign-in, passkeys in Security, app logos in docs (DEC-038) (46847f5)
- **design-system**: official provider and agent app marks (DEC-038) (609a922)
- **web**: public site on snapfzz.com, signed-in product on platform.snapfzz.com (DEC-037) (8eeb4b5)
- **web**: serve the web app on snapfzz.com, redirect www and platform (DEC-036) (48bf145)
- **billing**: one cron trigger runs periodic tasks by task_id (DEC-035) (8bca7e8)
- **repo**: production deploy script and hostnames (DEC-032, DEC-033) (235aa5b)
- **billing**: billing worker, AccountDO, checkout, webhooks, draws and pay links (cdff542)
- **agents**: flat mcp error results, usage and agents readmes, token lookup contract (24f4717)
- **agents**: mcp server with four tools, oauth discovery and gateway invoke; usage indexer and read (b6b2de2)
- **repo**: single-session dev stack with a dev router and e2e flow test (73b4f71)
- **repo**: dev stack script and e2e business flow test (cd8a7c5)
- **gateway**: add gateway core and worker, feedback domain with one-time URLs (d098939)
- **admin**: keep odoo on the vps behind a cloudflare tunnel and access (DEC-031) (587a1b0)
- **identity**: oauth for mcp apps with pkce, dcr, client metadata, consent and connections (3ebf808)
- **evm**: nine EVM APIs on the engine with golden vectors and the chain Worker (9d1a86a)
- **admin**: add gumpbox_workflows addon for agent-run sales and dunning rules (631712f)
- **admin**: add gumpbox_sales_ux addon with lightning-style crm screens (383b665)
- **admin**: add gumpbox_revenue addon with mrr, churn and x402 metrics (e84df37)
- **admin**: add gumpbox_theme addon with brand colors, font and logo (5f53b3b)
- **shared**: api engine with builders, per-version docs and schema lock (1510652)
- **shared**: api versions as products and one-time feedback tokens (f8b3534)
- **admin**: sales orders, invoices, x402 settlements and payment links in odoo (bca2292)
- **admin**: odoo addon with account mirror, signup funnel pipeline and signed webhook (50c2c66)
- **web**: pokemon-style draw cards with foil and flip reveal; record odoo admin decision (ffad417)
- **web**: connected apps with oauth consent, account area, grouped sidebar, game-style draw cards (40b08e4)
- **identity**: add auth worker with magic-link sign-in, sessions and api keys (758f4fa)
- **web**: account page, error docs, config English fields, tests, ci and readme (79e2205)
- **web**: marketing pages, auth flow, dashboard, billing, perks and draws (bd9e3f5)
- **repo**: add rust workspace, shared core and the gbx-docs generator (ADR-020) (4f5b78a)
- **pricing**: add English names, benefit effects and the test-key grant (e1f6831)
- **web**: scaffold next app, typed api client with mock, and landing page (d269ee3)
- **pricing**: year-end promotion config and validation (f82561f)

### Fixes

- **jobs**: security and billing review, and Polar is not payment-ready (#5) (7dc5900)
- **util**: From and Bill to are two equal cells across the invoice row (98fe238)
- **util**: the invoice is a standard invoice again, with aligned From and Bill to blocks (486b9dc)
- **repo**: the release writes the generated docs at the new version (e77c777)
- **cli**: write the commands lock one command per line so it stays under 1,000 lines (b087b4e)
- **catalog**: flow, receipt and statement read no chain or prices; launch card needs no storage network (eb46b0b)
- **jobs**: drop the CPU limit setting the Workers Free plan refuses (d29c4b2)
- **catalog**: list eth_blockNumber for evm.logs.export in the rpc needs (5bdf4b6)
- **gateway**: allow the Idempotency-Key header in CORS (6b22ac9)
- **jobs**: count upload rows as they stream in, so the free-call row limit holds for uploads (6b31c79)
- **evm**: check inline Merkle rows for duplicates at submit (9f7ae41)
- **admin**: bolt icon for the Snapfzz app, navbar mark centered (DEC-053) (943bd7e)
- **web**: wrap the MCP server url in the docs facts row; add MEM-036 (c62134b)
- **admin**: version theme image urls so browsers drop the old logo (DEC-053) (9c26fe2)
- **admin**: let the signed billing webhook past access (DEC-053) (9bd1dbe)
- **billing**: page admin accounts through two indexes, no temp sort (07eac62)
- **web**: redirect sign-in callbacks to the configured web origin (f1d635c)
- **identity**: skip the per-address magic-link limit in dev mode (9d23e09)
- **shared**: answer body_too_large with 413 (b4b1c5a)
- **security**: end open sessions and cli tokens of a banned account (4f64be0)
- **web**: show the not-found page when the api answers 404 (4c079c6)
- **feedback**: fill ticket columns when a report is submitted (0ef4d7e)
- **admin**: reject account events without an account, clamp days in stage (ca3a686)
- **admin**: start odoo 19 with a config-file master password (0d01240)
- **identity**: index approval.grant_id (7472dd7)
- **web**: chevron spacing on every dropdown, no sticky playground panels (cbce04b)
- **docs**: unique operationid per route in the openapi spec (a4a4e2f)
- **web**: table layout per table guidelines, error codes on one line per row (66f8147)
- **repo**: security worker admin token is founder-provided, admin routes fail closed until set (5074c07)
- **web**: monthly free-call perks shown as not pickable (dec-051) (5a8e65b)
- **gateway**: limit identity lookups and feedback submits per address (1c2c964)
- **status**: key the status cache without the query string so cache busting cannot reach D1 (eb41be3)
- **billing**: a customer request cannot put back a status a webhook changed (deb9276)
- **evm**: cap 7702 authorizations and type nesting so one call cannot burn CPU or the stack (f2afeb6)
- **billing**: bill overage when a plan lapses, and stop it during a failed payment (99d5be1)
- **usage**: bound the log filters under the D1 parameter limit (f0a0117)
- **usage**: keep every raw event within one queue message (d65ad30)
- **usage**: redact split recovery phrases, encoded query names and echoed feedback urls (5f4df1b)
- **billing**: a late release no longer refills the period a renewal reset (4c51990)
- **web**: always show the consent destination, no framing, rate-limit social start (07aa993)
- **identity**: harden client URL checks, cut old tokens to a narrowed connection (8623ae9)
- **billing**: reverse credits on refunds and keep revoked plans revoked (79451a1)
- **billing**: concurrent draw requests no longer save one pull twice (12a904d)
- **web**: public pages rise without fading in (fa1d451)
- **web**: contrast, ARIA names and no prefetch of the cross-host sign-in (32ad7af)
- **web**: OG images read their fonts from static assets on the Worker (0958cc4)
- **web**: read OG fonts on first render, not at import (dbc6680)
- **web**: wrap long response header values in the home demo (fbcddaa)
- **agents**: describe Snapfzz as blockchain APIs in MCP and llms.txt (DEC-039) (f53249d)
- **identity**: key cache TTL back to 300 s per DEC-040, tombstone 600 s (ce1ab90)
- **identity**: bind social sign-in to the browser that started it (login CSRF) (e3200f3)
- **web**: same-site next paths only, fixed sign-in error texts, consent warning for self-registered apps (23f88ca)
- **repo**: dev mode is opt-in and production fails closed (M1) (3e45344)
- **shared**: sign the internal call over method, path, query and body, cap bodies, validate networks (L1, L7, L8, M5) (3963907)
- **gateway**: enforce OAuth scopes and the daily limit, remember bad keys briefly, pass only well-formed errors (H2, M2, M5) (df07556)
- **identity**: fetch client metadata only at authorize, restrict app names, detect token reuse (M3, M4, L3, L4, L5) (2a2d2c9)
- **billing**: grant a Polar order only for the quoted amount, and enforce the daily limit (H1, H2, L2, L6) (4b772d8)
- **usage**: bounded recompute, covering window index, 100-day minute retention, feedback list indexes (ed4ea84)
- **billing**: order and ledger indexes, cleanup tasks, subscription sweep that cannot starve (8885a47)
- **repo**: check every SQL statement plan against the migrations in the release gate (70d66d7)
- **billing**: drop empty metadata values from Polar checkouts, which top-ups were refused for (ebb4e6b)
- **identity**: social redirects build their own headers, as Response::redirect headers are immutable (2b30ac4)
- **web**: offer ES256 passkeys only, as the auth Worker verifies (d77faae)
- **web**: read redirect hosts per request, as OpenNext fills env on request (405ec61)
- **repo**: deploy continues past the account cron trigger limit (5be1821)
- **web**: allow 127.0.0.1 as a dev origin; record the e2e result and dev stack lessons (221c348)
- **admin**: drop stock crm stages after install, one lost button, no default owner (1be65ca)
- **admin**: unhide leads without a salesperson and fix navbar entry colors in the theme (51c086a)
- **admin**: reference the crm tag model from sales_team in workflow access rules (21f516b)
- **admin**: keep the active navbar entry readable in the theme (962935f)
- **admin**: use odoo 19 group-by filter syntax in sales ux search view (b846c06)
- **admin**: use odoo 19 group-by filter syntax in revenue views (d352e7e)
- **admin**: use odoo 19 search view syntax for group-by filters (f9917f5)

### CLI command changes

- jackpot added
- jackpot.spin added

## 0.1.3 (2026-12-06)

### Features

- **web**: hero balanced like a two-column landing, agent prompt joined to the demo (9dac4f5)
- **web**: simplify approval list and approval card (11798d8)
- **web**: simplify sign-in, consent and device screens (70c13ce)
- **web**: launch video in the home hero, two columns with the text on the left (20e3a15)
- **util**: redraw the fund flow as cards joined by chain-coloured bands (9684af5)
- **util**: the invoice API makes a payment request with a lighter notice and a balanced page (be6d1b1)

### Fixes

- **util**: From and Bill to are two equal cells across the invoice row (f8b6689)
- **util**: the invoice is a standard invoice again, with aligned From and Bill to blocks (25a0242)

## 0.1.2 (2026-12-06)

### Features

- **cli**: jobs list, show --wait, result and cancel for queued APIs (f2c77f0)

### Fixes

- **repo**: the release writes the generated docs at the new version (d046b1b)

### CLI command changes

- jobs.cancel added
- jobs.list added
- jobs.result added
- jobs.show added

## 0.1.1 (2026-12-06)

### Features

- **util**: every generated image and document carries the use notice; legal pages rewritten (d73b7f8)
- **edge**: forward heavy calls and jobs to the engine host (d6f31de)
- **host**: engine host container with call and job-run endpoints (55dff5e)
- **catalog**: add a host flag on versions and mark the heavy evm apis (24f6c8d)
- **util**: invoice, receipt and statement pages as PDFs built in Rust, no Browser Run (b0bcfc4)
- **util**: chart, PnL card, flow diagram, launch card, invoice and receipt APIs (90a9f46)
- **gateway**: white_label perk reaches the Workers; engine gets a PDF port and digest vectors (d2652eb)
- **shared**: rpc resolver with public directory failover (32c36bd)
- **catalog**: rpc provider test with one method map for every API (1effa61)
- **usage**: keep logs 1 year under the account id and add the logs_export perk (306d2d4)
- **pricing**: +5% credits perk and +25% credits reward replace the vanity ones (DEC-067) (79581b4)
- **catalog**: local runtime for the four GPU tools, free in the CLI (DEC-062, ADR-041) (77d7e06)
- **cli**: local salt create2, salt create3 and vanity miners on all CPU cores (0f0e965)
- **docs**: generated reference for the queued EVM APIs and the jobs error codes (1a229f5)
- **web**: the job perks are pickable; live heavy APIs are not on every plan (a303736)
- **gateway**: route queue-r2 APIs to the jobs Worker and serve /v1/jobs and /v1/uploads (1c7bb28)
- **jobs**: jobs domain, queue consumers, results in R2, uploads, credits settled at the end (3f560eb)
- **catalog**: versions for the four queued EVM APIs (f06036c)
- **billing**: priority_queue and monthly_free_calls perks, holds for jobs, no_free reserve (74ff34f)
- **evm**: queued merkle.distribution, lp.optimize, lp.backtest, logs.export with on-chain tests (e103bad)
- **shared**: job APIs in the engine, with in-memory I/O for golden vectors (32b129a)
- **catalog**: public RPC directory split by chain, probe script (DEC-059, DEC-060) (00e6583)
- **catalog**: version the four evm container APIs and put them in the document tier (6cbb094)
- **evm**: compile, decompile, source.verify and storage.diff with vectors from a local anvil chain (6b8f571)
- **gateway**: carry the account's log retention in the raw event (e61b3e3)
- **billing**: logs_30d, x402_no_markup, sla_9999 and dedicated_engineer take effect (86249a3)
- **catalog**: v1 entries for the six pure evm APIs, regenerated docs (267d9b9)
- **evm**: pure APIs vm.execute, bls.aggregate, route.split, contract.diagram, abi.sdk, natspec.docs (3c60dc5)
- **evm**: fee.l2, proof.verify, abi.openapi, aa.userop with anvil-recorded vectors (9fc6232)
- **repo**: list evm RPC_* and BUNDLER_* secret names for production (39c8286)
- **catalog**: add RPC columns for evm fee.l2, proof.verify, abi.openapi, aa.userop (ff3f285)
- **repo**: keep the internal Odoo console out of the app version (DEC-058) (11193ba)
- **repo**: one app version, one release script and changelog (DEC-057, ADR-039) (734e8cf)

### Fixes

- **cli**: write the commands lock one command per line so it stays under 1,000 lines (17df99f)
- **catalog**: flow, receipt and statement read no chain or prices; launch card needs no storage network (72a0807)
- **jobs**: drop the CPU limit setting the Workers Free plan refuses (7891c6c)
- **catalog**: list eth_blockNumber for evm.logs.export in the rpc needs (aa5b76a)
- **gateway**: allow the Idempotency-Key header in CORS (ef12c8a)
- **jobs**: count upload rows as they stream in, so the free-call row limit holds for uploads (d5d5850)
- **evm**: check inline Merkle rows for duplicates at submit (95aa51a)

### CLI command changes

- salt.create2 added
- salt.create3 added
- vanity added
- zk.prove added

## 0.1.0 (2026-12-06)

First public release.

- Platform: gateway, identity, billing (plans, credits, draws, perks), usage, audit logs, feedback, status page and the MCP server, with the first nine EVM APIs.
- Web app at snapfzz.com and platform.snapfzz.com.
- Console: Odoo addons for accounts, orders, sales, revenue, workflows, secrets and sign-in through Cloudflare Access.
- `@snapfzz/cli` 0.1.0 on npm: sign in with a one-time code, find and call APIs, manage keys, connected agents, usage, logs, billing, perks and draws.
