# `evm.type_too_complex`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**ABI or typed-data type is nested too deeply or is too large.**

Type text is at most 4,096 characters and types nest at most 32 levels (arrays and tuples together). EIP-712 typed data has at most 64 struct types, 64 fields each. Real contracts stay far below these.

## What to do

Flatten the type, or send the part of the ABI or typed data that the call needs.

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
    "code": "evm.type_too_complex",
    "docs": "https://snapfzz.com/docs/errors/evm.type_too_complex",
    "fix": "Flatten the type, or send the part of the ABI or typed data that the call needs.",
    "message": "ABI or typed-data type is nested too deeply or is too large",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
