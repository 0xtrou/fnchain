# `jackpot.closed`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The jackpot is not running.**

Spins are taken between `starts_at` and `ends_at` of the jackpot config. Outside that window no spin is taken and none is used.

## What to do

Check `GET /v1/jackpot` for when it runs.

## Details

| | |
|---|---|
| Type | `gone` |
| HTTP status | 410 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | billing |
| Since | 0.1.4 |

## Example

```json
{
  "error": {
    "code": "jackpot.closed",
    "docs": "https://snapfzz.com/docs/errors/jackpot.closed",
    "fix": "Check `GET /v1/jackpot` for when it runs.",
    "message": "The jackpot is not running",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "gone"
  }
}
```
