# ADR-033 · Our own edge security layer, no Cloudflare WAF

- Status: Accepted
- Date: 2026-12-06

## Context
The founder asked for an edge security layer that we build and manage ourselves, like seitrace-workspace does, with no Cloudflare WAF ("mình không dùng WAF của Cloudflare mà tự build như seitrace-workspace"), and to bring over the bagaofficial security packages ("nghiên cứu bagaofficial security packages, đưa qua đây quản lý luôn").

What we had: per-account rps in the `AccountDO` (FR-GW-7), KV fixed-window limits in `edge::rate_limit` (sign-in links, client registrations), and two Cloudflare Workers Rate Limiting bindings (`LOOKUP_LIMIT`, `FEEDBACK_LIMIT`, MEM-028). No zone WAF rules (`deploy/zone.json` has none). Nothing refused scanners asking for `/.env` or `/wp-login.php`, and nobody could ban an address, a client, an email or an account.

Sources studied (local clones, read only):
- **bagaofficial guard as th.legal runs it** (`th.legal` `packages/runtime/src/security/`, ADR-0224 there): `guard.ts`, `signatures.ts`, `fingerprint.ts`, `ban-snapshot.ts`, `normalise.ts`, `redact.ts`, `client.ts`, their tests, plus `packages/security` (headers, per-isolate limiter) and `security-headers.ts`.
- **seitrace-workspace blacklist** (`src/application/blacklist`, `workspace-api/v1/admin/blacklist.controller.ts`): an admin-managed list by type, each entry with a note and `created_by`.

## Decision
1. **No Cloudflare security product.** No WAF rules, no Bot Management, no Workers Rate Limiting bindings. The `[[ratelimits]]` bindings and `edge::limit_ip` are removed; MEM-029 records the replacement. Cloudflare stays the platform (ADR-002): the guard reads only what every request carries (`CF-Connecting-IP`, `request.cf` TLS and network fields).
2. **A new domain, `packages/security`** (ADR-019):
   - `core/` (`snapfzz-security-core`, pure): severe signatures (`signatures.rs`, the th.legal list without regular expressions, adapted to our surfaces), fingerprint (`fingerprint.rs`), burst rules and per-isolate counters (`burst.rs`), the decision table (`guard.rs`), the ban snapshot and its cache state (`snapshot.rs`), watch events (`event.rs`), ban kinds and admin queries (`bans.rs`), errors (`errors.rs`).
   - `edge/` (`snapfzz-security-edge`): the glue every public Worker calls. It lives in the domain, not in `packages/shared/edge`, because it is security logic; `packages/shared` keeps no business logic.
   - `workers/security` (`snapfzz-security-security`): event ingest, bans, settings, snapshot publishing. No public route.
   - `migrations/0600_security.sql`: D1 `core` tables `security_bans`, `security_events`, `security_settings`. Range 0600–0699 (0400–0499 stays reserved for agents, 0500–0599 is status).
3. **Policy** (kept from the source):
   - normal traffic passes untouched and is never recorded;
   - a severe path signature is refused: `404 route_not_found`, or `403 security.refused` when the owner's hard-ban switch is on; it is recorded as a watch event (once per address and signature per 60 s);
   - a per-address burst on a sensitive endpoint answers `429 security.too_many_requests` with `retry_after_s`, and records one watch event per window;
   - an active ban (address, or a fingerprint that is not browser-like) answers `403 security.banned` and is not reported again;
   - the guard never writes a ban: bans are the owner's manual action;
   - a cross-site request (`Sec-Fetch-Site: cross-site`) is never grounds for action: no hard ban, never a ban candidate;
   - fail open: a snapshot that does not load, a missing binding or a report that does not arrive lets traffic through; a severe signature is still refused;
   - the hot path awaits nothing once the snapshot is warm: a few string checks and set lookups.
4. **Burst rules** (per isolate, approximate by design, `burst.rs`): sign-in (`POST /v1/auth/magic-link`, `/v1/auth/verify`, `/v1/auth/passkey/*`, `GET /v1/auth/social/*/start`) 20 per 60 s; OAuth `POST /oauth/register` and `/oauth/token` 30 per 60 s; feedback submits `POST /v1/feedback/{token}` 20 per 60 s; identity lookups for keys the cache does not know (gateway and MCP, counted after the cache misses) 60 per 60 s. Valid keys are never counted.
5. **Bans** follow the seitrace blacklist (kind, value, note, `created_by`), with five kinds: `ip`, `fp`, `email`, `email_domain` (a domain and its subdomains), `account`.
   - `ip` and `fp`: every public Worker and the web app answer 403. `fp` applies only to clients that are not browser-like: millions of people share a browser fingerprint.
   - `email`, `email_domain`, `account`: identity refuses a magic link request and every sign-in (magic link verify, social callback, passkey) through `issue_session`; the gateway and the MCP Worker refuse a banned account after the key lookup.
6. **Ban snapshot through KV.** After every ban or settings change the security Worker writes the whole list to KV `KEYS` (`snapfzz-keys`) under `security:snapshot`: addresses, fingerprints, `sha256("email:" + email)`, domains, account ids and the settings. Edge isolates read it once per 60 s, keep it in memory, refresh it in the background when stale, keep the last good copy when a load fails (retry after 5 s), and a cold isolate waits at most 300 ms. KV rather than an internal endpoint because:
   - every public Worker except billing, usage read and status already binds `KEYS`, and the web app can bind it without a secret;
   - a read needs no signature and no extra Worker hop, and KV is read at the edge location;
   - an internal endpoint would make every isolate call the security Worker, which then becomes a dependency of every host, including the status page.

   A ban reaches the edge within about two minutes (KV propagation plus the isolate TTL). Emails are hashed so the copy every isolate holds names no person.
7. **Watch events** go from the edge to `POST /internal/security/events` on the security Worker through the `SECURITY` service binding, after the response (`waitUntil`), signed with `INTERNAL_SECRET`. The web app signs the same scheme with its own `SECURITY_INGEST_SECRET`, which the ingest also accepts and which opens nothing else. Events never hold secrets: headers and the query go through the audit-log redaction (`snapfzz_shared_core::exchange`, ADR-031) plus OAuth `code` and `state`, bodies are never read, the fingerprint keeps profile headers only. Events are kept 90 days (a slice is deleted on each ingest; no cron, DEC-035).
8. **Enforcement, first thing in `fetch`:** gateway (`api.`), MCP, identity (`auth.`), billing (except `POST /v1/webhooks/polar`, which Polar signs and which is never banned or counted by address), usage read, status probe, and the web app (Next.js middleware, a TypeScript twin in `packages/web/lib/security`: signatures, address and fingerprint bans, refusal pages with the same security headers as the signed-in pages). The feedback Worker has no public host; the gateway's guard covers it. On the Worker hosts every refusal is a registered error in the FR-GW-5 JSON shape.
9. **Owner management:** `/v1/admin/security/*` on the security Worker, forwarded by the gateway like `/v1/admin/feedback/*` (ADR-032), with `Authorization: Bearer <SNAPFZZ_ADMIN_TOKEN>`, compared in constant time, refused when the secret is missing: list, add and remove bans; list watch events (by address, fingerprint or signature, cursor, oldest first); read and change the settings (`hard_ban` off by default, `auto_watch` on by default). Odoo (`snapfzz_admin`) mirrors bans and events every 5 minutes; adding or removing a ban in Odoo calls the platform first; a watch event has "Ban this IP" and "Ban this fingerprint".
10. **Errors** (ADR-020): `security.banned`, `security.refused`, `security.too_many_requests`, `security.admin_unauthorized`, `security.ban_not_found`.

## Consequences
- Deploy order: apply `0600_security.sql`, deploy `snapfzz-security-security` first (the others bind it), then the Workers and the web app. New platform secret `SECURITY_INGEST_SECRET` (security Worker and web), generated by `scripts/deploy.ts`. The security Worker also gets `INTERNAL_SECRET` and `SNAPFZZ_ADMIN_TOKEN`. New bindings: `SECURITY` on every public Worker and the web app; `KEYS` on billing, usage read, status and the web app.
- Counting is per isolate, so a flood spread over many Cloudflare locations gets through more than the limit, as with the binding it replaces. The AccountDO's per-account rps and the KV limits stay.
- A wrong signature refuses real people. Every signature is anchored to a segment or an extension, and the tests check every route of every host, every catalog endpoint and every docs page, in Rust and in TypeScript.
- The status probe now reads the snapshot and may report events; it fails open, so the status page does not depend on the security Worker (ADR-030 still holds for its record).
- The Odoo addon needs an upgrade and the parameter `snapfzz.security_api_base` (or it uses `snapfzz.feedback_api_base`).
- Rejected: Cloudflare WAF and rate limiting rules (the founder's decision, and they cannot be reviewed or tested in the repo); a ban written by the guard itself (false positives would lock out real people with no owner in the loop); D1 reads on the hot path; one internal endpoint for the snapshot (see 6); a copy of the guard in `packages/shared/edge` (business logic in shared).
