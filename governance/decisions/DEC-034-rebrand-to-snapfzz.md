# DEC-034 · Rebrand to Snapfzz

- Status: Decided
- Date: 2026-12-05
- Decided by: founder
- Supersedes: DEC-032 (hostnames), DEC-002 (product name and domain), DEC-033 (sender address only; Resend stays)
- Depends on: none

## Decision
The founder moved the product to the Snapfzz organization: "đổi qua org snapfzz đi. domain cũng đã có trên cloudflare rồi". The change covers everything: domain, brand, identifiers, and the GitHub repository.

- **Name:** Snapfzz. The site shows "Snapfzz API".
- **Logo:** the orange lightning mark from `0xtrou/snapfzz` (`assets/logo.svg`), now in `packages/design-system/brand/snapfzz-api*.{svg,png}`. It replaces the Gumpbox mark (context.md, gumpbox-hq DEC-047).
- **Identifiers:** every `gbx` and `gumpbox` prefix becomes `snapfzz`. The founder chose `snapfzz_` over a short form.
  - API keys: `snapfzz_live_…` and `snapfzz_test_…`. The dashboard shows 16 characters of the key.
  - Sessions: `snapfzzs.…`. OAuth tokens: `snapfzzo_…`.
  - Workers: `snapfzz-<domain>-<worker>`. Rust crates: `snapfzz-*`. npm scope: `@snapfzz-api`.
  - Headers: `X-Snapfzz-*` and `Snapfzz-Version`. Environment variables: `SNAPFZZ_*`. Odoo addons: `snapfzz_*`.
- **Hostnames:**

| Hostname | Worker |
|---|---|
| `platform.snapfzz.com` | `snapfzz-web-web` (site, dashboard, docs) |
| `api.snapfzz.com` | `snapfzz-gateway-gateway` |
| `mcp.snapfzz.com` | `snapfzz-agents-mcp` |
| `auth.snapfzz.com` | `snapfzz-identity-auth` |
| `billing.snapfzz.com` | `snapfzz-billing-billing` |
| `usage.snapfzz.com` | `snapfzz-usage-read` |

- **Gumpbox hostnames:** all `*.gumpbox.com` routes to the old Workers are removed. The old `gumpbox-console` is not restored. Founder: "Gỡ hết, không trả console".
- **Email:** Resend sends as `Snapfzz <no-reply@updates.snapfzz.com>`, the same subdomain pattern as before (founder: "đổi email thành updates.snapfzz.com"). `updates.snapfzz.com` must be verified in Resend, and the key in `SNAPFZZ_RESEND_API_KEY` (read by `scripts/deploy.ts`) must be allowed to send from it. On 2026-12-05 the key in use only allowed the old Gumpbox domain.
- **Repository:** it moves to the Snapfzz GitHub organization. The founder transfers it; GitHub redirects the old URL. Until then, links to `Gumpbox/gumpbox-api-platform` stay as they are.

## Consequences
- Production data so far holds only smoke-test accounts. Keys made under `gbx_` stop working.
- Records written before this DEC keep their old names; records are not rewritten.
- References to the sibling repo `gumpbox-hq` and its `gumpbox-wording` skill stay as they are.
