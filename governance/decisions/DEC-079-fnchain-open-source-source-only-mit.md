# DEC-079 · Fnchain: the blockchain APIs become an open-source, source-only project (MIT); Snapfzz moves to world models

- Status: Decided
- Date: 2026-12-13
- Decided by: founder (2026-12-13)
- Supersedes:
  - DEC-001 (Polar account and entity), DEC-007 (final prices after beta), DEC-026 (sales in Odoo with Polar as provider) and DEC-077 (payments after every merchant of record refused): there is no commercial launch. The MoonPay Commerce proposal (DEC-078 and ADR-053 in open PR #40) is moot.
  - DEC-002 (product domain and name), DEC-034 (rebrand to Snapfzz) and DEC-041 (product name Snapfzz): the project is named Fnchain.
  - DEC-008 (repository licence): MIT.
  - DEC-032, DEC-036 and DEC-037 (production hostnames): hosts are configuration of each deployment; the split between a public site host and a platform host stays as a pattern.
  - DEC-054 (business X account): no social accounts are linked.
  - DEC-073 (product analytics with PostHog) as far as the production project goes: analytics stays in the code and is off unless a deployment sets its own key.
  - DEC-074 (uptime by UptimeRobot) as far as the public page goes: a status page is a setting of each deployment, empty by default.
  - DEC-069 only in its deploy clause: there is no production to deploy. Its workflow stays in force: every change is a pull request that passes `bun run gate`, the founder approves and merges, agents never push to or merge into `main`, and commits carry the founder's identity with the agent's `Co-Authored-By:` trailer. DEC-071 (test in the container) stays too.
- Depends on: MEM-062, MEM-064 (no merchant of record accepted the product), ADR-054.

## Context
The payment providers did not approve the blockchain API product (MEM-062, MEM-064), so it will not launch commercially. The name Snapfzz now belongs to a different business: a world model provider built on https://github.com/0xtrou/hrlwm. The production deployment is shut down separately; nothing in this repository touches that infrastructure.

## Decision
1. **Name.** The codebase is **Fnchain**. Nothing in the repository presents itself as Snapfzz any more: crates `fnchain-*`, npm `@fnchain/*` and `@fnchain/cli`, the CLI binary `fnchain`, Workers `fnchain-<domain>-<worker>`, headers `X-Fnchain-*` and `Fnchain-Version`, env vars `FNCHAIN_*`, the Odoo addons `fnchain_*`. Old ADR, DEC and MEM records are history and keep the word Snapfzz.
2. **Licence.** MIT, copyright "2026 Fnchain contributors". `LICENSE`, `CONTRIBUTING.md` and `SECURITY.md` (private reports through GitHub security advisories) are at the root.
3. **Source-only.** No hosted service, no sales and no support promise. People run Fnchain themselves on their own Cloudflare account and, for the heavier engines, their own VPS (`docs/self-host.md`). The founder may resume commercial work later if payment policy changes.
4. **No production identity in the repository.** No real domains, account ids, D1, KV or R2 ids, Polar product ids, PostHog key, status page or VPS hostnames. `deploy/production.json` and `deploy/sandbox.json` are removed; `deploy/example.json` is the documented template (ADR-054).
   - No placeholder domains either (founder, 2026-12-13): no `example.com` or similar anywhere in code, docs, config or the site. Domains come only from the operator's deploy config (`YOUR_DOMAIN` tokens in the template, refused by `scripts/deploy.ts` until filled in). Docs and copy say "your domain" or use relative paths; generated docs, `llms.txt` and OpenAPI carry no host; tests use `localhost` or `127.0.0.1`.
5. **Commercial code stays, off.** Credits, the three plans, Polar checkout, benefits, draws, the free jackpot and top-ups remain in the code so they can be revived, behind `billing.enabled` in the deploy config, false by default (ADR-054).
6. **Brand.** A new, original Fnchain mark (two interlocked links on a slate tile, teal accent `#2BC4A8`) and wordmark replace the Snapfzz logo. The Snapfzz name, logo and lightning mark stay with the Snapfzz business: Fnchain must not use, recolour or adapt them, and their files are removed from the tree (founder, 2026-12-13; a copy was archived for the founder from `main`).
7. **Repository.** The GitHub URL is `https://github.com/Snapfzz/fnchain` until the founder moves it; the web keeps it in one constant (`GITHUB_URL` in `packages/web/lib/site.ts`).

## Consequences
- Open commercial questions (DEC-010 agent trial, DEC-013 agent daily spend default, DEC-014 year-end sale details) wait until billing is revived.
- The `fnchain` npm scope and package name are not claimed yet; publishing the CLI is a later step for the founder.
- Agents keep working through pull requests (DEC-069 workflow); "deploy" no longer has a meaning in this repository.
