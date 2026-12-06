# `identity.too_many_approvals`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Too many pending approval requests.**

An account can have at most 20 pending approval requests.

## What to do

Approve, deny or cancel the pending requests, or wait 10 minutes for them to expire.

## Details

| | |
|---|---|
| Type | `rate_limited` |
| HTTP status | 429 |
| Retry unchanged | yes, with backoff |
| Credits used | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.too_many_approvals",
    "docs": "https://snapfzz.com/docs/errors/identity.too_many_approvals",
    "fix": "Approve, deny or cancel the pending requests, or wait 10 minutes for them to expire.",
    "message": "Too many pending approval requests",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "rate_limited"
  }
}
```
