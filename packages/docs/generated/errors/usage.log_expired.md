# `usage.log_expired`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Stored request and response are gone.**

The request is in the log index, but its stored request and response could not be found. They are written a few seconds after the call.

## What to do

Wait a few seconds if the call is new. Otherwise the record is not available.

## Details

| | |
|---|---|
| Type | `gone` |
| HTTP status | 410 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | usage |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "usage.log_expired",
    "docs": "https://snapfzz.com/docs/errors/usage.log_expired",
    "fix": "Wait a few seconds if the call is new. Otherwise the record is not available.",
    "message": "Stored request and response are gone",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "gone"
  }
}
```
