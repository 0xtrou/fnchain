# `security.too_many_requests`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Too many requests from this address.**

This address sent too many requests to a sensitive endpoint (sign-in, app registration, feedback, unknown keys) in a short time.

## What to do

Wait for `retry_after_s` seconds, then try again. Send a valid key: valid keys are never counted.

## Details

| | |
|---|---|
| Type | `rate_limited` |
| HTTP status | 429 |
| Retry unchanged | yes, with backoff |
| Credits charged | none |
| Raised by | security |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "security.too_many_requests",
    "docs": "https://snapfzz.com/docs/errors/security.too_many_requests",
    "fix": "Wait for `retry_after_s` seconds, then try again. Send a valid key: valid keys are never counted.",
    "message": "Too many requests from this address",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "rate_limited"
  }
}
```
