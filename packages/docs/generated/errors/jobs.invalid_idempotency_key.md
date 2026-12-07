# `jobs.invalid_idempotency_key`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The Idempotency-Key is not valid.**

The key must be 1 to 64 characters: letters, digits, `-`, `_` or `.`.

## What to do

Send a shorter key made of those characters, for example a UUID.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | jobs |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "jobs.invalid_idempotency_key",
    "docs": "https://snapfzz.com/docs/errors/jobs.invalid_idempotency_key",
    "fix": "Send a shorter key made of those characters, for example a UUID.",
    "message": "The Idempotency-Key is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
