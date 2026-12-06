# `jackpot.cooldown`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Too soon for another spin.**

An account spins the free jackpot at most once every two hours (`cooldown_minutes` in `packages/pricing/jackpot.json`). The limit is shared by the website and the CLI. `next_spin_at` and `retry_after_s` say when the next spin is allowed.

## What to do

Spin again at `next_spin_at`. `GET /v1/jackpot` shows it too.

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
    "code": "jackpot.cooldown",
    "docs": "https://snapfzz.com/docs/errors/jackpot.cooldown",
    "fix": "Spin again at `next_spin_at`. `GET /v1/jackpot` shows it too.",
    "message": "Too soon for another spin",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "rate_limited"
  }
}
```
