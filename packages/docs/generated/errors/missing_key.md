# `missing_key`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No API key was sent.**

The request has no `Authorization: Bearer` header.

## What to do

Create a key in the dashboard and send it as `Authorization: Bearer snapfzz_live_...`.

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
    "code": "missing_key",
    "docs": "https://platform.snapfzz.com/docs/errors/missing_key",
    "fix": "Create a key in the dashboard and send it as `Authorization: Bearer snapfzz_live_...`.",
    "message": "No API key was sent",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
