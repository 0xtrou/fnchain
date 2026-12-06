# `identity.oauth_authorization_pending`

<!-- Generated from code by snapfzz-docs 0.1.2 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Waiting for the person to enter the code.**

Device sign-in (RFC 8628): the code has not been allowed or denied on the website yet.

## What to do

Poll the token endpoint again after `interval` seconds.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | yes, with backoff |
| Credits used | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.oauth_authorization_pending",
    "docs": "https://snapfzz.com/docs/errors/identity.oauth_authorization_pending",
    "fix": "Poll the token endpoint again after `interval` seconds.",
    "message": "Waiting for the person to enter the code",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "invalid_input"
  }
}
```
