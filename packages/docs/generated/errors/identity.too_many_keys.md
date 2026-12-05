# `identity.too_many_keys`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Too many API keys.**

An account can have at most 50 active keys.

## What to do

Revoke keys you no longer use, then create a new one.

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
    "code": "identity.too_many_keys",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.too_many_keys",
    "fix": "Revoke keys you no longer use, then create a new one.",
    "message": "Too many API keys",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
