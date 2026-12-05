# ADR-024 · One-time feedback URL on every API response

- Status: Accepted
- Date: 2026-12-05

## Context
On 2026-12-05 the founder asked for every API response to carry its own feedback and bug-report URL ([DEC-025](../decisions/DEC-025-feedback-urls.md)):
- an agent can submit to it right away;
- the URL works once and is tied to the session.

Agents are the main users (ADR-012). An agent that sees a wrong result, a confusing error or bad docs should report it in the same step, with the exact request attached. It should not have to find a support page.

## Decision
1. **Every response from the gateway carries a feedback URL**: success, error, HTTP or MCP.
   - Header: `X-Feedback-Url: https://api.<domain>/v1/feedback/fb.<token>`.
   - Error bodies also hold it as `error.feedback_url`.
   - MCP results put it in `_meta.feedback_url`.
   - API output schemas do not change.
2. **The token is signed, not stored.** `fb.<base64url(claims)>.<hmac>`, with claims:
   - `request_id`, `account_id`, `api_id`, `api_version`, `status`;
   - `exp`: 7 days after the request.

   HMAC-SHA256 with `FEEDBACK_SECRET`. No write happens on the request path, so ADR-015's single per-request write stands.
3. **One use.** `POST /v1/feedback/{token}` stores one row in D1 `core` table `feedback`, with `request_id` unique. A second submit for the same request returns `feedback.already_submitted`. No API key is needed: the token is the credential, and it can only describe its own request.
4. **Body:**
   ```json
   { "kind": "bug" | "wrong_result" | "docs" | "error_message" | "feature" | "other",
     "message": "…", "expected": "…", "agent": "name/version" }
   ```
   - `message` is up to 4,000 characters; `expected` and `agent` are optional.
   - The stored row adds the claims from the token.
   - No payloads are stored besides what the agent writes (NFR-SEC-5). Agents are told not to include secrets. Text that looks like a private key or mnemonic is rejected (ADR-006).
5. **Owner.** A new domain, `packages/feedback`, with Worker `gbx-feedback-feedback`:
   - the gateway routes `/v1/feedback/*` to it;
   - it owns the `feedback` table;
   - it gives the account its own reports, and the team all of them through an internal endpoint.

   Submitting is free.
6. Errors: `feedback.invalid_token`, `feedback.expired`, `feedback.already_submitted`, `feedback.secret_detected`, all registered in code (ADR-020).

## Consequences
- Every report names the exact request, API and version, so it can be traced to the raw event and logs by `request_id`.
- The URL leaks nothing beyond its own request id and API. It expires after 7 days and works once.
- The dashboard can show "reports from your agents" per key, and we can count reports per API version.
