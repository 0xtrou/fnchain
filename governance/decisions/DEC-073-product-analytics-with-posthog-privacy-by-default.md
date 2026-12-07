# DEC-073 · Product analytics with PostHog, privacy by default

- Status: Decided
- Date: 2026-12-07
- Decided by: founder (2026-12-07)
- Supersedes: none
- Depends on: ADR-050, ADR-033, ADR-006, ADR-043, MEM-049

## Decision
- The website (snapfzz.com) and the console (platform.snapfzz.com) use PostHog for product analytics, in the founder's existing project on the **US** cloud (project 233876). The public project key is in `deploy/production.json`; with no key, analytics is off and no script loads.
- **Collect only what we need.** Consent first for anything stored or linked to a person:
  - before a choice: memory only (no cookie, no localStorage), anonymous pageviews and the product events below;
  - accepted: first-party cookie and localStorage, autocapture and session replay on public pages only, `identify` with the account id;
  - declined, or Do Not Track / Global Privacy Control: nothing is sent and what was stored is removed;
  - a plain cookie notice (Accept / Decline, equal buttons, remembered six months on both hosts) and "Cookie settings" in the footer.
- **Never collected:** API keys, secrets, tokens and sign-in links; wallet addresses, transaction hashes, calldata and API request or response bodies (playground, docs, console); emails and names; query strings that can carry tokens (`token`, `key`, `code`, `next`, `state`, device codes). URLs keep their path, dynamic ids are replaced by route names, and only `utm_*` and `ref` survive.
- **Routes:**
  - sign-in, auth, OAuth consent, device, pay, mock checkout and approvals: a bare pageview, nothing else, never recorded;
  - console and account: explicit events only, no autocapture, no replay;
  - public pages: autocapture with element attributes masked, text kept only on plain content pages, never on the API playground; replay with every input masked and code blocks, the playground and the install prompt blocked.
- **Identity:** the internal account id (`acc_…`) only, with `plan_id` and `created_month`. `reset()` on sign-out.
- **IP:** the proxy does not forward the visitor's IP and events skip GeoIP, so PostHog never sees it. The founder also turns on "Discard client IP data" in the project as a second guard.
- **Events** (`packages/web/lib/analytics/events.ts`, the only list): `sign_up`, `sign_in`, `api_key_created` (mode), `plan_checkout_started` (plan id, billing), `plan_changed` (plan ids), `topup_started`, `jackpot_spin` (prize tier), `draw_pulled` (count, best tier), `docs_search` (query length and result count; the text only when it is an API id), `install_prompt_copied`, `mcp_setup_copied`, `cli_command_copied`.
- **Legal:** the privacy policy and the terms describe analytics in general terms (third-party service providers, data categories, purposes, legal bases, cookies and the choice to decline, retention, processors and transfers in general, rights), with no vendor names. Last updated 2026-12-07.

## Founder steps
1. In PostHog (project 233876, US): Settings, Project, "Discard client IP data" on.
2. Data retention for events and recordings: set the shortest plan option that still covers the reports you want.
3. Session replay: turn on "Record user sessions" only if you want replays; the code starts a recording only after Accept and only on public pages.
