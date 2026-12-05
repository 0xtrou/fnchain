# `invalid_key`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**API key is not valid.**

The key is malformed, unknown, revoked or rolled.

## What to do

Check the key, or create a new one in the dashboard.

## Details

| | |
|---|---|
| Type | `unauthorized` |
| HTTP status | 401 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "invalid_key",
    "docs": "https://platform.snapfzz.com/docs/errors/invalid_key",
    "fix": "Check the key, or create a new one in the dashboard.",
    "message": "API key is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
