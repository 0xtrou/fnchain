# `invalid_key`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**API key is not valid.**

The key is malformed, unknown, revoked or rolled.

## What to do

Check the key, or create a new one at https://platform.snapfzz.com/app/keys.

## Details

| | |
|---|---|
| Type | `unauthorized` |
| HTTP status | 401 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "invalid_key",
    "docs": "https://snapfzz.com/docs/errors/invalid_key",
    "fix": "Check the key, or create a new one at https://platform.snapfzz.com/app/keys.",
    "message": "API key is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
