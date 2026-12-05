# `forbidden`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Not allowed.**

The caller is signed in but may not do this.

## What to do

Check that you use the right account or key.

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
    "code": "forbidden",
    "docs": "https://platform.snapfzz.com/docs/errors/forbidden",
    "fix": "Check that you use the right account or key.",
    "message": "Not allowed",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
