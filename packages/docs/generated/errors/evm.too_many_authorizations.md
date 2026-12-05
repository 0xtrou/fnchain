# `evm.too_many_authorizations`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Transaction has too many EIP-7702 authorizations.**

Every authorization needs its own signature recovery, so one call decodes at most 32 of them.

## What to do

Decode a transaction with 32 authorizations or fewer, or split the list across several transactions.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | evm |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "evm.too_many_authorizations",
    "docs": "https://snapfzz.com/docs/errors/evm.too_many_authorizations",
    "fix": "Decode a transaction with 32 authorizations or fewer, or split the list across several transactions.",
    "message": "Transaction has too many EIP-7702 authorizations",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
