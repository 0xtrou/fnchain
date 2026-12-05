# `evm.abi_args_mismatch`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Arguments do not match the function.**

The number of arguments, or a value's type, does not match the function's inputs.

## What to do

Send one JSON value per input, in order: integers as strings, addresses and bytes as 0x hex, tuples and arrays as JSON arrays.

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
    "code": "evm.abi_args_mismatch",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.abi_args_mismatch",
    "fix": "Send one JSON value per input, in order: integers as strings, addresses and bytes as 0x hex, tuples and arrays as JSON arrays.",
    "message": "Arguments do not match the function",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
