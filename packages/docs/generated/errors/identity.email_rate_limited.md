# `identity.email_rate_limited`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Too many sign-in emails.**

At most 5 sign-in links are sent per email address per hour.

## What to do

Use the latest link in your inbox, or wait and try again.

## Details

| | |
|---|---|
| Type | `rate_limited` |
| HTTP status | 429 |
| Retry unchanged | yes, with backoff |
| Credits charged | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.email_rate_limited",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.email_rate_limited",
    "fix": "Use the latest link in your inbox, or wait and try again.",
    "message": "Too many sign-in emails",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "rate_limited"
  }
}
```
