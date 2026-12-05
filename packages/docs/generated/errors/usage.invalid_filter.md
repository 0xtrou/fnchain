# `usage.invalid_filter`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Log filter is not valid.**

A filter, sort or time value of `GET /v1/logs` is not one the log accepts. The `field` property names it.

## What to do

Use the values the field allows: `status` as 2xx, 4xx, 5xx or a code from 100 to 599, `channel` as http, mcp or x402, `mode` as live or test, `sort` from the documented list, `from` and `to` as Unix milliseconds or RFC 3339.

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
    "code": "usage.invalid_filter",
    "docs": "https://snapfzz.com/docs/errors/usage.invalid_filter",
    "fix": "Use the values the field allows: `status` as 2xx, 4xx, 5xx or a code from 100 to 599, `channel` as http, mcp or x402, `mode` as live or test, `sort` from the documented list, `from` and `to` as Unix milliseconds or RFC 3339.",
    "message": "Log filter is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
