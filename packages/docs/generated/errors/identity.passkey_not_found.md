# `identity.passkey_not_found`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No such passkey.**

The passkey does not exist on this account.

## What to do

List your passkeys and use one of those ids.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.passkey_not_found",
    "docs": "https://snapfzz.com/docs/errors/identity.passkey_not_found",
    "fix": "List your passkeys and use one of those ids.",
    "message": "No such passkey",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
