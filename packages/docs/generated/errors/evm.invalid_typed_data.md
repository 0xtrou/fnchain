# `evm.invalid_typed_data`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**EIP-712 typed data is not valid.**

The typed data must have `types`, `primaryType`, `domain` and `message`, and every value must match its declared type.

## What to do

Send the same JSON object you passed to eth_signTypedData_v4.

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
    "code": "evm.invalid_typed_data",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.invalid_typed_data",
    "fix": "Send the same JSON object you passed to eth_signTypedData_v4.",
    "message": "EIP-712 typed data is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
