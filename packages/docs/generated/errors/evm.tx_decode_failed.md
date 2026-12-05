# `evm.tx_decode_failed`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Raw transaction could not be decoded.**

The bytes are not a valid signed transaction: bad RLP, a missing field, extra bytes after the transaction, or an unknown type byte.

## What to do

Send the signed transaction exactly as returned by eth_getRawTransactionByHash or by the signer, as 0x hex. Supported types: legacy, 0x01, 0x02, 0x03 and 0x04.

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
    "code": "evm.tx_decode_failed",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.tx_decode_failed",
    "fix": "Send the signed transaction exactly as returned by eth_getRawTransactionByHash or by the signer, as 0x hex. Supported types: legacy, 0x01, 0x02, 0x03 and 0x04.",
    "message": "Raw transaction could not be decoded",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
