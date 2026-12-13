# security

Our own edge security layer, used in place of the Cloudflare WAF ([ADR-033](../../governance/adrs/ADR-033-own-edge-security-layer.md), [DEC-052](../../governance/decisions/DEC-052-own-edge-security-no-cloudflare-waf.md)). The guard is ported from th.legal (bagaofficial) and the ban list from seitrace-workspace.

## Packages
- `core/` (`fnchain-security-core`): pure Rust, unit-tested. It holds:
  - path normalising;
  - the severe probe signatures, tested against every route and catalog endpoint;
  - the client fingerprint (identical in Rust and TypeScript, with a golden value);
  - the per-isolate burst rules;
  - the ban snapshot and its cache;
  - security events and their redaction;
  - the guard decision;
  - admin input checks;
  - the `errors!` registry: `security.banned`, `security.refused`, `security.too_many_requests`, `security.admin_unauthorized`, `security.ban_not_found`.
- `edge/` (`fnchain-security-edge`): the glue for workers-rs that each Worker calls.
  - `guard(req, env, ctx, surface)` runs first in `fetch`.
  - `key_miss` limits identity lookups for unknown keys.
  - `refuse_account` and `refuse_email` enforce account and email bans.
  - It reads KV `security:snapshot` (60 s cache, stale-while-revalidate, at most 300 ms cold) and reports events to `SECURITY`.
- `workers/security` (`fnchain-security-security`, no public route, port 8795 in the dev stack):
  - `POST /internal/security/events` (signed with `INTERNAL_SECRET`, or `SECURITY_INGEST_SECRET` from the web app);
  - the admin routes `/v1/admin/security/{bans,events,settings,snapshot}` (`FNCHAIN_ADMIN_TOKEN`), forwarded by the gateway;
  - `GET /health`.
- `migrations/0600_security.sql`: `security_bans`, `security_events` (kept 90 days) and `security_settings` in D1 `fnchain-core`.

The web app has a TypeScript port in `packages/web/lib/security/`, run from `middleware.ts`.

## Rules
- The guard fails open. A missing snapshot, a KV error or a failed report never refuses a valid request.
- Cross-site requests (`Sec-Fetch-Site: cross-site`) are never acted on, so a page elsewhere cannot get a visitor banned.
- Probe signatures answer a 404, which looks like any unknown route. The answer is `security.refused` (403) only when hard ban is on.
- Only this Worker writes `security_*` and `security:snapshot`. Bans and settings change only through the admin API (Odoo).

Contracts: [internal-contracts.md section 8](../../governance/product/design/internal-contracts.md) and [console-api.md section 7](../../governance/product/design/console-api.md).
