# `evm.no_code_at_address`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No contract code at this address.**

The node returned empty code for the address: it is an account without code, a contract that was destroyed, or the wrong network.

## What to do

Check the address and the `network`. Send `bytecode` instead if you have the runtime code.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | evm |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "evm.no_code_at_address",
    "docs": "https://snapfzz.com/docs/errors/evm.no_code_at_address",
    "fix": "Check the address and the `network`. Send `bytecode` instead if you have the runtime code.",
    "message": "No contract code at this address",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
