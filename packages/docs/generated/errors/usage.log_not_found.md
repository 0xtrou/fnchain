# `usage.log_not_found`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Request not found in the log.**

No request with this id belongs to the account, or it is older than the 30 days the log keeps.

## What to do

Check the request id (`X-Request-Id` of the response) and open it within 30 days.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | usage |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "usage.log_not_found",
    "docs": "https://snapfzz.com/docs/errors/usage.log_not_found",
    "fix": "Check the request id (`X-Request-Id` of the response) and open it within 30 days.",
    "message": "Request not found in the log",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
