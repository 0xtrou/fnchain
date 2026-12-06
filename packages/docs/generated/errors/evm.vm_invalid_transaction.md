# `evm.vm_invalid_transaction`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**EVM call cannot start.**

The EVM refused the call before running any code: the gas limit does not cover the intrinsic gas of the calldata, the caller cannot pay `value`, the nonce does not match, or the init code is too large for the hardfork.

## What to do

Raise `gas_limit`, give the caller (`from`) a balance in `state`, or shorten the code and calldata. The message says which rule failed.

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
    "code": "evm.vm_invalid_transaction",
    "docs": "https://snapfzz.com/docs/errors/evm.vm_invalid_transaction",
    "fix": "Raise `gas_limit`, give the caller (`from`) a balance in `state`, or shorten the code and calldata. The message says which rule failed.",
    "message": "EVM call cannot start",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
