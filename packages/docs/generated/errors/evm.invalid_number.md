# `evm.invalid_number`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Input is not a valid integer.**

Amounts and other integers are strings: decimal digits, or 0x-prefixed hex. Floats, signs where none is allowed and values above the type's range are rejected.

## What to do

Send the integer in the smallest unit (wei) as a decimal string, for example "1000000000000000000".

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
    "code": "evm.invalid_number",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.invalid_number",
    "fix": "Send the integer in the smallest unit (wei) as a decimal string, for example \"1000000000000000000\".",
    "message": "Input is not a valid integer",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
