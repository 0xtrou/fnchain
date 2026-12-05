# `evm.rlp_decode_failed`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Bytes are not valid RLP.**

The data is truncated, uses a non-canonical length or single-byte form, or has bytes after the first item.

## What to do

Send one complete, canonical RLP item as 0x hex.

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
    "code": "evm.rlp_decode_failed",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.rlp_decode_failed",
    "fix": "Send one complete, canonical RLP item as 0x hex.",
    "message": "Bytes are not valid RLP",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
