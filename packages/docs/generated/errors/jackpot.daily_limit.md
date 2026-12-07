# `jackpot.daily_limit`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No spins left today.**

An account has two free jackpot spins per UTC day (`daily_spins`), shared by the website and the CLI.

## What to do

Spin again at `next_spin_at` (after 00:00 UTC and the two-hour wait).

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
    "code": "jackpot.daily_limit",
    "docs": "https://snapfzz.com/docs/errors/jackpot.daily_limit",
    "fix": "Spin again at `next_spin_at` (after 00:00 UTC and the two-hour wait).",
    "message": "No spins left today",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "rate_limited"
  }
}
```
