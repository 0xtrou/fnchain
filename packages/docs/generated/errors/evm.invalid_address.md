# `evm.invalid_address`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Input is not a valid EVM address.**

An address must be 20 bytes of 0x-prefixed hex. Mixed-case addresses must match their EIP-55 checksum.

## What to do

Send a 0x-prefixed 40-digit address. Use all lowercase if you do not have the checksummed form.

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
    "code": "evm.invalid_address",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.invalid_address",
    "fix": "Send a 0x-prefixed 40-digit address. Use all lowercase if you do not have the checksummed form.",
    "message": "Input is not a valid EVM address",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
