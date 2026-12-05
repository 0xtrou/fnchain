# `billing.daily_limit_reached`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Connection reached its daily limit.**

The person who connected this app set a daily spending limit, and this call would take today's credits past it. Days are UTC. Calls that cost no credits still work.

## What to do

Wait until the limit resets at 00:00 UTC (see `retry_after_s`), or ask the account owner to raise the limit under Connections.

## Details

| | |
|---|---|
| Type | `rate_limited` |
| HTTP status | 429 |
| Retry unchanged | yes, with backoff |
| Credits charged | none |
| Raised by | billing |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "billing.daily_limit_reached",
    "docs": "https://snapfzz.com/docs/errors/billing.daily_limit_reached",
    "fix": "Wait until the limit resets at 00:00 UTC (see `retry_after_s`), or ask the account owner to raise the limit under Connections.",
    "message": "Connection reached its daily limit",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "rate_limited"
  }
}
```
