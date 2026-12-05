# `invalid_session`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Session is not valid.**

The dashboard session is missing, expired or signed out.

## What to do

Sign in again.

## Details

| | |
|---|---|
| Type | `unauthorized` |
| HTTP status | 401 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "invalid_session",
    "docs": "https://platform.snapfzz.com/docs/errors/invalid_session",
    "fix": "Sign in again.",
    "message": "Session is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
