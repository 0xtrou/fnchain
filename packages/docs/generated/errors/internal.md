# `internal`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Internal error.**

Something broke on our side. It is logged with the request id.

## What to do

Retry. If it keeps failing, contact support with the request id.

## Details

| | |
|---|---|
| Type | `internal` |
| HTTP status | 500 |
| Retry unchanged | yes, with backoff |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "internal",
    "docs": "https://snapfzz.com/docs/errors/internal",
    "fix": "Retry. If it keeps failing, contact support with the request id.",
    "message": "Something went wrong on our side. Retry, and quote the request id if it keeps failing.",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "internal"
  }
}
```
