# `evm.invalid_hex`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Input is not valid hex.**

A field that must be 0x-prefixed hex has other characters, an odd number of digits or the wrong length.

## What to do

Send 0x-prefixed hex with an even number of digits and the length the field expects. The `field` property names it.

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
    "code": "evm.invalid_hex",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.invalid_hex",
    "fix": "Send 0x-prefixed hex with an even number of digits and the length the field expects. The `field` property names it.",
    "message": "Input is not valid hex",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
