# ADR-032 · Feedback tickets as conversations, answered from Odoo

- Status: Accepted
- Date: 2026-12-05

## Context
ADR-026 stores one report per request and lets the account read its own reports (`GET /v1/feedback`). Nobody can answer: an agent that reports a wrong result never learns what happened, and the team has no place to reply. The founder asked for a separate Feedback page where the signed-in account sees its tickets, filters them, and reads and answers each one as a messenger-style conversation, with the team answering from Odoo ([DEC-045](../decisions/DEC-045-audit-log-feedback-tickets-mobile-bleed.md)).

## Decision
1. **A report is a ticket.** The row in `feedback` (ADR-026) is the ticket and its first message, written by the agent. Migration `0302_tickets.sql` adds to that row:
   - `ticket_status`: `open`, `answered` or `closed`;
   - `last_message_at`, `last_author`, `last_preview`: what the list shows, so it needs no join;
   - `last_team_at` and `account_read_at`: a ticket is unread while a team reply is newer than the last visit;
   - `updated_at`: any change, for the team's incremental sync.

   Messages after the report are rows of `feedback_messages` (`author` is `account` or `team`; `author_ref` is the Odoo user, never shown to the account). The report is not copied into it.
2. **Status rules.**
   - A reply from the account sets `open`, also when the ticket was closed.
   - A reply from the team sets `answered`.
   - The account or the team can close a ticket. The account can open it again (`POST .../status`).
   - A ticket holds at most 200 messages (`feedback.ticket_full`).
3. **Account endpoints** (dashboard session, own account only; another account's ticket answers `feedback.ticket_not_found`). The gateway already forwards `/v1/feedback/*`, and the web calls them through the API origin like `GET /v1/feedback`:
   - `GET /v1/feedback/tickets?status=&kind=&api=&q=&cursor=&limit=` returns tickets, `next_cursor` and `counts` per status and per kind. Each count leaves its own facet out of its filter, so a chip shows what choosing it would give;
   - `GET /v1/feedback/tickets/{id}` returns the ticket and its messages;
   - `POST /v1/feedback/tickets/{id}/messages` `{body}` returns `201` and the ticket;
   - `POST /v1/feedback/tickets/{id}/status` `{status: open|closed}`;
   - `POST /v1/feedback/tickets/{id}/read` marks team replies read.

   A reply is at most 4,000 characters and gets the same secret check as a report: key-like text is rejected, not redacted (ADR-006).
4. **Team endpoints, for Odoo** (`Authorization: Bearer <SNAPFZZ_ADMIN_TOKEN>`, the pattern of `/v1/admin/*` in billing, not the signed internal header, which only reaches Workers through service bindings):
   - `GET /v1/admin/feedback/tickets?updated_since=&account_id=&status=&kind=&cursor=&limit=`, oldest change first so a cursor never skips a row;
   - `GET /v1/admin/feedback/tickets/{id}`;
   - `POST /v1/admin/feedback/tickets/{id}/messages` `{body, author?}` (sets `answered`);
   - `POST /v1/admin/feedback/tickets/{id}/close`.

   The gateway forwards `/v1/admin/feedback/*` to the feedback Worker, which checks the token. The feedback Worker needs the `SNAPFZZ_ADMIN_TOKEN` secret.
5. **Odoo mirrors tickets.** `snapfzz_admin` keeps `snapfzz.feedback.ticket` and `snapfzz.feedback.message`, filled by a 5-minute cron from the team list. Reply and Close call the platform first, then replace the local copy with the answer, so Odoo never holds state the platform does not. Odoo never writes to D1 (ADR-023). Its parameter `snapfzz.feedback_api_base` is the API origin.
6. **Web.** `/app/feedback`: a ticket list with search and status and kind chips on the left, the conversation on the right. Filters and the open ticket are in the URL (`?status=&kind=&t=`). On a phone the list and the conversation are separate full screens.
7. Errors, registered in code (ADR-020): `feedback.ticket_not_found`, `feedback.ticket_full`, `feedback.admin_unauthorized`.

## Consequences
- Existing rows get `ticket_status = 'open'` and `last_message_at = created_at` from the migration. Apply `0302_tickets.sql` before deploying the Worker.
- `GET /v1/feedback` (the old report list) stays, unchanged.
- A team reply shows up for the account on its next visit; there is no push. A notification (email) is a later decision.
- The Odoo copy can lag up to 5 minutes behind the platform, or until someone presses Refresh on a ticket.
- Rejected: copying the report into `feedback_messages` (two sources of truth for the first message); signed internal calls from Odoo (Odoo is not a Worker); live-proxying the list from Odoo (Odoo has no virtual list model, and the team could not filter or group).
