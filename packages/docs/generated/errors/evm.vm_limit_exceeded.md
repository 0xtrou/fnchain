# `evm.vm_limit_exceeded`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**EVM call is over a limit.**

The call asks for more than one request may use: gas above 30,000,000, code above 49,152 bytes, calldata above 128 KiB, more than 64 accounts or 4,096 storage slots.

## What to do

Send less state: only the accounts and slots the call reads, and a lower gas limit. The `field` property names the limit.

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
    "code": "evm.vm_limit_exceeded",
    "docs": "https://snapfzz.com/docs/errors/evm.vm_limit_exceeded",
    "fix": "Send less state: only the accounts and slots the call reads, and a lower gas limit. The `field` property names the limit.",
    "message": "EVM call is over a limit",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
