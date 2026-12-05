# `identity.passkey_invalid`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Passkey sign-in failed.**

The passkey is unknown, the challenge expired or was already used (challenges last 5 minutes), or the signature did not check out. We do not say which.

## What to do

Try again, or sign in with another method.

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
    "code": "identity.passkey_invalid",
    "docs": "https://snapfzz.com/docs/errors/identity.passkey_invalid",
    "fix": "Try again, or sign in with another method.",
    "message": "Passkey sign-in failed",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
