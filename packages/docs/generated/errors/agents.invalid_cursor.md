# `agents.invalid_cursor`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Pagination cursor is not valid.**

The `cursor` of a list request is not one this server returned. Comes back as a JSON-RPC error with this object in `data.error`.

## What to do

Send the `nextCursor` of the previous page unchanged, or leave `cursor` out to start again.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | agents |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "agents.invalid_cursor",
    "docs": "https://snapfzz.com/docs/errors/agents.invalid_cursor",
    "fix": "Send the `nextCursor` of the previous page unchanged, or leave `cursor` out to start again.",
    "message": "Pagination cursor is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
