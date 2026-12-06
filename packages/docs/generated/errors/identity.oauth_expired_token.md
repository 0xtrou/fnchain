# `identity.oauth_expired_token`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Device code expired.**

Device sign-in: the code was not used within 15 minutes, or it was already exchanged.

## What to do

Start the sign-in again to get a new code.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.oauth_expired_token",
    "docs": "https://snapfzz.com/docs/errors/identity.oauth_expired_token",
    "fix": "Start the sign-in again to get a new code.",
    "message": "Device code expired",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
