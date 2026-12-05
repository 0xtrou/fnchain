# `identity.invalid_token`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Access token is not valid.**

The OAuth access token is unknown, expired or was revoked with its connection.

## What to do

Refresh the token, or connect the app again.

## Details

| | |
|---|---|
| Type | `unauthorized` |
| HTTP status | 401 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.invalid_token",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.invalid_token",
    "fix": "Refresh the token, or connect the app again.",
    "message": "Access token is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
