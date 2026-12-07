# `jackpot.same_mailbox`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**This mailbox already spins in another account.**

An older account has the same mailbox: the same address with a +tag, or for Gmail with other dots. The free jackpot is one account per mailbox.

## What to do

Spin from the first account of this mailbox.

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
    "code": "jackpot.same_mailbox",
    "docs": "https://snapfzz.com/docs/errors/jackpot.same_mailbox",
    "fix": "Spin from the first account of this mailbox.",
    "message": "This mailbox already spins in another account",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
