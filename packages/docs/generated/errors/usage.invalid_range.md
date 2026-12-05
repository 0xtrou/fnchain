# `usage.invalid_range`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Usage range is not valid.**

`days` must be 1 to 90, `limit` 1 to 200, and `mode` live or test.

## What to do

Send a value inside the range.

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
    "code": "usage.invalid_range",
    "docs": "https://platform.snapfzz.com/docs/errors/usage.invalid_range",
    "fix": "Send a value inside the range.",
    "message": "Usage range is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
