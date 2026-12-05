# `evm.invalid_signature`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Signature is not valid.**

The signature is not 65 bytes (r, s, v) or 64 bytes (EIP-2098), has an unknown v, or no public key can be recovered from it.

## What to do

Send the 65-byte signature as 0x hex, with v as 0, 1, 27 or 28.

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
    "code": "evm.invalid_signature",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.invalid_signature",
    "fix": "Send the 65-byte signature as 0x hex, with v as 0, 1, 27 or 28.",
    "message": "Signature is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
