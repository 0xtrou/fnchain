# `evm.invalid_bls_point`

<!-- Generated from code by snapfzz-docs 0.1.1 (packages/docs). Do not edit: run `bun run docs:build`. -->

**BLS key or signature is not a valid point.**

A BLS12-381 public key (48 bytes) or signature (96 bytes) is not a compressed point on the curve in the prime-order subgroup, or a public key is the point at infinity.

## What to do

Send the compressed encoding exactly as Ethereum clients produce it: 48-byte public keys and 96-byte signatures as 0x hex, with the compression flag set.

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
    "code": "evm.invalid_bls_point",
    "docs": "https://snapfzz.com/docs/errors/evm.invalid_bls_point",
    "fix": "Send the compressed encoding exactly as Ethereum clients produce it: 48-byte public keys and 96-byte signatures as 0x hex, with the compression flag set.",
    "message": "BLS key or signature is not a valid point",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
