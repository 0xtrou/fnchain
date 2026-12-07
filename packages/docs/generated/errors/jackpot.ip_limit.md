# `jackpot.ip_limit`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Too many spins from this network today.**

The free jackpot takes a few spins per IP address per UTC day across all accounts (`ip_daily_spins`). The failed spin costs nothing and does not use a spin.

## What to do

Spin again after 00:00 UTC (see `retry_after_s`), or from your own network.

## Details

| | |
|---|---|
| Type | `rate_limited` |
| HTTP status | 429 |
| Retry unchanged | yes, with backoff |
| Credits used | none |
| Raised by | billing |
| Since | 0.1.4 |

## Example

```json
{
  "error": {
    "code": "jackpot.ip_limit",
    "docs": "https://snapfzz.com/docs/errors/jackpot.ip_limit",
    "fix": "Spin again after 00:00 UTC (see `retry_after_s`), or from your own network.",
    "message": "Too many spins from this network today",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "rate_limited"
  }
}
```
