# `evm.invalid_abi`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**ABI or function signature is not valid.**

The JSON ABI, ABI fragment or human-readable signature could not be parsed, or names a function that is not in it.

## What to do

Send a JSON ABI array or one function fragment, or a signature such as "transfer(address,uint256)". Name the function when the ABI has several.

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
    "code": "evm.invalid_abi",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.invalid_abi",
    "fix": "Send a JSON ABI array or one function fragment, or a signature such as \"transfer(address,uint256)\". Name the function when the ABI has several.",
    "message": "ABI or function signature is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
