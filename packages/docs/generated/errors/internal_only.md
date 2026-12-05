# `internal_only`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Internal endpoint.**

This endpoint only answers other Snapfzz Workers (signed internal header).

## What to do

Call the public API instead.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "internal_only",
    "docs": "https://platform.snapfzz.com/docs/errors/internal_only",
    "fix": "Call the public API instead.",
    "message": "Internal endpoint",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
