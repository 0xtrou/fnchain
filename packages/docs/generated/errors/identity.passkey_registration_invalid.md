# `identity.passkey_registration_invalid`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Passkey could not be added.**

The challenge expired or was already used, the response is for another site, or the passkey does not use ES256 (P-256). The message says which.

## What to do

Start adding the passkey again.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.passkey_registration_invalid",
    "docs": "https://snapfzz.com/docs/errors/identity.passkey_registration_invalid",
    "fix": "Start adding the passkey again.",
    "message": "Passkey could not be added",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
