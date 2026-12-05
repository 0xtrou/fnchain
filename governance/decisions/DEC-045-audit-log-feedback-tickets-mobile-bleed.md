# DEC-045 · Audit log of requests, feedback tickets as conversations, full-width sections on phones

- Status: Decided
- Date: 2026-12-05
- Decided by: founder
- Supersedes: none
- Depends on: DEC-028, DEC-035, DEC-037

## Decision
1. **Audit log.** Every API request and response is kept as an audit log, with the raw data stored on R2. The dashboard lets the account look up a request by its id.
2. **Feedback tickets.** The platform has a separate Feedback page. The signed-in account sees its feedback tickets, filters them, and reads and answers each one as a messenger-style conversation. The agent's report is the first message.
3. **The team answers from Odoo.** Replies and closing happen in the admin app, not in a new tool. How: [ADR-032](../adrs/ADR-032-feedback-tickets-as-conversations.md).
4. **Phones.** Sections (cards, tables, code blocks) run edge to edge on a phone screen. Their own padding is the only inset.

## Consequences
- The audit log has its own record. This DEC only states the decision.
- The Feedback page and the Odoo ticket screens follow ADR-032.
- The full-width rule applies to every page of the web app, so new sections use the shared classes in `packages/web/app/styles/bleed.css`.
