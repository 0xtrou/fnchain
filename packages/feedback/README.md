# feedback

Every API response carries a one-time feedback URL (ADR-026). This domain stores what agents send to it.

| | |
|---|---|
| Worker | `fnchain-feedback-feedback` (`workers/feedback`), port 8791; the gateway forwards `/v1/feedback/*` to it |
| Stores | D1 `core` tables `feedback` (`migrations/0300_feedback.sql`, `request_id` unique; ticket columns from `0302_tickets.sql`) and `feedback_messages` |
| Core | `fnchain-feedback-core`: token check, body validation, secret detection, ticket queries and JSON (`tickets.rs`). Pure |
| Errors | `feedback.invalid_token` 401, `feedback.expired` 410, `feedback.already_submitted` 409, `feedback.secret_detected` 400, `feedback.ticket_not_found` 404, `feedback.ticket_full` 409, `feedback.admin_unauthorized` 401 |
| Secrets | `FEEDBACK_SECRET` (same as the gateway), `INTERNAL_SECRET`, `FNCHAIN_ADMIN_TOKEN` (team endpoints) |

## Endpoints
- `POST /v1/feedback/{token}` `{kind, message, expected?, agent?}` → `201 {id}`. No key: the token is the credential. `kind` is `bug`, `wrong_result`, `docs`, `error_message`, `feature`, `idea` or `other`. `message` and `expected` are at most 4,000 characters, `agent` 100.
- `GET /v1/feedback?limit=&before=` (dashboard session or CLI `console` token, checked through identity `/internal/principal`) → `{reports, next_before}`, newest first.
- `GET /internal/feedback` (signed) → every report, for the team.

## Tickets (ADR-032)
A report is a ticket and its first message. Status is `open`, `answered` or `closed`. A reply from the account sets `open` (also on a closed ticket), a reply from the team sets `answered`. A ticket is unread while a team reply is newer than `account_read_at`. At most 200 messages after the report; each is at most 4,000 characters and gets the secret check of a report.

Account endpoints (dashboard session or CLI token, own tickets only; the gateway forwards `/v1/feedback/*`):
- `GET /v1/feedback/tickets?status=&kind=&api=&q=&cursor=&limit=` → `{tickets, next_cursor, counts: {status, kind}}`, latest conversation first. `status` is the ticket status; `http_status` is the reported response's.
- `GET /v1/feedback/tickets/{id}` → `{ticket, messages}`. The first message is the agent's report (`author: agent`, with `expected`).
- `POST /v1/feedback/tickets/{id}/messages` `{body}` → `201 {ticket, messages}`.
- `POST /v1/feedback/tickets/{id}/status` `{status: open|closed}`.
- `POST /v1/feedback/tickets/{id}/read`.

Team endpoints (`Authorization: Bearer <FNCHAIN_ADMIN_TOKEN>`, forwarded by the gateway; Odoo calls them):
- `GET /v1/admin/feedback/tickets?updated_since=&account_id=&status=&kind=&cursor=&limit=` → oldest change first.
- `GET /v1/admin/feedback/tickets/{id}`.
- `POST /v1/admin/feedback/tickets/{id}/messages` `{body, author?}`.
- `POST /v1/admin/feedback/tickets/{id}/close`.

## Rules
- The token is signed, never stored. A report that is rejected (invalid body, secret) does not use up the link. Only a stored report does.
- Text that looks like a secret is rejected, not redacted: API keys, session tokens, PEM private keys, extended keys, WIF, a long hex or base58 string right after "private key" or "seed", Solana key byte arrays, and recovery phrases (ADR-006). A bare transaction hash or signature is allowed: agents report those, and they have the same shape as a key.
- Logs never include the path (it holds the token).
