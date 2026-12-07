# `jackpot.disposable_email`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No free spins for a disposable email address.**

The account's email is at a disposable email provider. It can sign in and buy, but it cannot spin the free jackpot.

## What to do

Sign in with a permanent email address to spin.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | billing |
| Since | 0.1.4 |

## Example

```json
{
  "error": {
    "code": "jackpot.disposable_email",
    "docs": "https://snapfzz.com/docs/errors/jackpot.disposable_email",
    "fix": "Sign in with a permanent email address to spin.",
    "message": "No free spins for a disposable email address",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
