# `identity.same_mailbox`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Free test credits are used by another account.**

An older account has the same mailbox: the same address with a +tag, or for Gmail with other dots. Free test credits go to one account per mailbox. This account can still buy and use live keys.

## What to do

Create a live key, or use test keys in the first account of this mailbox.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | identity |
| Since | 0.1.4 |

## Example

```json
{
  "error": {
    "code": "identity.same_mailbox",
    "docs": "https://snapfzz.com/docs/errors/identity.same_mailbox",
    "fix": "Create a live key, or use test keys in the first account of this mailbox.",
    "message": "Free test credits are used by another account",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
