# `evm.invalid_rlp_value`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Value cannot be RLP encoded.**

RLP encodes byte strings and lists. Each leaf must be 0x hex (bytes), a non-negative decimal string (an integer) or a JSON integer.

## What to do

Use JSON arrays for lists and 0x hex or decimal strings for leaves.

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
    "code": "evm.invalid_rlp_value",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.invalid_rlp_value",
    "fix": "Use JSON arrays for lists and 0x hex or decimal strings for leaves.",
    "message": "Value cannot be RLP encoded",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
