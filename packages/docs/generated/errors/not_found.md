# `not_found`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Resource not found.**

The key, order, link or other resource does not exist or belongs to another account.

## What to do

Check the id.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "not_found",
    "docs": "https://platform.snapfzz.com/docs/errors/not_found",
    "fix": "Check the id.",
    "message": "Resource not found",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
