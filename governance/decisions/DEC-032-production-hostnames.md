# DEC-032 · Production hostnames on gumpbox.com

- Status: Decided
- Date: 2026-12-05
- Decided by: founder
- Supersedes: DEC-002 (domain part; the product name stays open there)

## Decision
The founder chose to replace the current `platform.gumpbox.com` console with the new web app. The API lives on `api.gumpbox.com`. `gumpbox.com` and `www.gumpbox.com` stay on `gumpbox-www`.

| Hostname | Worker |
|---|---|
| `platform.gumpbox.com` | `gbx-web-web` (site, dashboard, docs), replacing `gumpbox-console` |
| `api.gumpbox.com` | `gbx-gateway-gateway` (public API, `/v1/feedback/*`) |
| `mcp.gumpbox.com` | `gbx-agents-mcp` |
| `auth.gumpbox.com` | `gbx-identity-auth` (sign-in, keys, OAuth) |
| `billing.gumpbox.com` | `gbx-billing-billing` (checkout, Polar webhooks, pay links) |
| `usage.gumpbox.com` | `gbx-usage-read` |

`gbx-evm-chain`, `gbx-feedback-feedback` and `gbx-usage-indexer` have no public hostname; they are reached through service bindings and the queue.
