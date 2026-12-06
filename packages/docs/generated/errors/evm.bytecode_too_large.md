# `evm.bytecode_too_large`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Bytecode is too large.**

Runtime bytecode is at most 49,152 bytes (twice the EIP-170 limit of 24,576, for init code and future limits). The input is empty or larger.

## What to do

Send the runtime bytecode of one contract, as returned by eth_getCode.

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
    "code": "evm.bytecode_too_large",
    "docs": "https://snapfzz.com/docs/errors/evm.bytecode_too_large",
    "fix": "Send the runtime bytecode of one contract, as returned by eth_getCode.",
    "message": "Bytecode is too large",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
