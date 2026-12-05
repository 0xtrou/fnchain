# `evm.calldata_decode_failed`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Calldata does not match the ABI.**

The selector is not in the ABI, or the bytes after it are not a valid ABI encoding of the function's inputs.

## What to do

Check that the ABI belongs to the contract that received the call, and that the calldata is complete.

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
    "code": "evm.calldata_decode_failed",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.calldata_decode_failed",
    "fix": "Check that the ABI belongs to the contract that received the call, and that the calldata is complete.",
    "message": "Calldata does not match the ABI",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
