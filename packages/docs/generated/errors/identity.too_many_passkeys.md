# `identity.too_many_passkeys`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Too many passkeys.**

An account can have at most 20 passkeys.

## What to do

Remove passkeys you no longer use, then add a new one.

## Details

| | |
|---|---|
| Type | `conflict` |
| HTTP status | 409 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.too_many_passkeys",
    "docs": "https://snapfzz.com/docs/errors/identity.too_many_passkeys",
    "fix": "Remove passkeys you no longer use, then add a new one.",
    "message": "Too many passkeys",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
