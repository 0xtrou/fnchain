# `rate_limited`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Too many requests.**

The account went over its plan's requests per second (FR-GW-7).

## What to do

Wait for `Retry-After` seconds, then retry. The rate_x2 benefit doubles the limit.

## Details

| | |
|---|---|
| Type | `rate_limited` |
| HTTP status | 429 |
| Retry unchanged | yes, with backoff |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "rate_limited",
    "docs": "https://platform.snapfzz.com/docs/errors/rate_limited",
    "fix": "Wait for `Retry-After` seconds, then retry. The rate_x2 benefit doubles the limit.",
    "message": "Too many requests",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "rate_limited"
  }
}
```
