# `usage.invalid_cursor`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Log cursor is not valid.**

The `cursor` was not issued for this sort and direction, or it was changed.

## What to do

Send the `next_cursor` of the previous page with the same `sort` and `dir`, or start again without a cursor.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | usage |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "usage.invalid_cursor",
    "docs": "https://snapfzz.com/docs/errors/usage.invalid_cursor",
    "fix": "Send the `next_cursor` of the previous page with the same `sort` and `dir`, or start again without a cursor.",
    "message": "Log cursor is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
