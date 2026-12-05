# `identity.passkey_already_registered`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Passkey is already registered.**

This authenticator credential is already saved on an account.

## What to do

Use a different authenticator, or remove the old passkey first.

## Details

| | |
|---|---|
| Type | `conflict` |
| HTTP status | 409 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.passkey_already_registered",
    "docs": "https://snapfzz.com/docs/errors/identity.passkey_already_registered",
    "fix": "Use a different authenticator, or remove the old passkey first.",
    "message": "Passkey is already registered",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
