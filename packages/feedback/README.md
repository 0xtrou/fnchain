# feedback

Every API response carries a one-time feedback URL (ADR-026). This domain stores what agents send to it.

| | |
|---|---|
| Worker | `snapfzz-feedback-feedback` (`workers/feedback`), port 8791; the gateway forwards `/v1/feedback/*` to it |
| Stores | D1 `core` table `feedback` (`migrations/0300_feedback.sql`), `request_id` unique |
| Core | `snapfzz-feedback-core`: token check, body validation, secret detection. Pure |
| Errors | `feedback.invalid_token` 401, `feedback.expired` 410, `feedback.already_submitted` 409, `feedback.secret_detected` 400 |
| Secrets | `FEEDBACK_SECRET` (same as the gateway), `INTERNAL_SECRET` |

## Endpoints
- `POST /v1/feedback/{token}` `{kind, message, expected?, agent?}` → `201 {id}`. No key: the token is the credential. `kind` is `bug`, `wrong_result`, `docs`, `error_message`, `feature`, `idea` or `other`. `message` and `expected` are at most 4,000 characters, `agent` 100.
- `GET /v1/feedback?limit=&before=` (dashboard session, checked through identity `/internal/sessions/verify`) → `{reports, next_before}`, newest first.
- `GET /internal/feedback` (signed) → every report, for the team.

## Rules
- The token is signed, never stored. A report that is rejected (invalid body, secret) does not use up the link. Only a stored report does.
- Text that looks like a secret is rejected, not redacted: API keys, session tokens, PEM private keys, extended keys, WIF, a long hex or base58 string right after "private key" or "seed", Solana key byte arrays, and recovery phrases (ADR-006). A bare transaction hash or signature is allowed: agents report those, and they have the same shape as a key.
- Logs never include the path (it holds the token).
