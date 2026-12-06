# `evm.invalid_event`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The event definition is not valid.**

The event must be a Solidity event signature with its parameter names, for example `Transfer(address indexed from, address indexed to, uint256 value)`.

## What to do

Send the full event signature. Mark indexed parameters with `indexed`.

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
    "code": "evm.invalid_event",
    "docs": "https://snapfzz.com/docs/errors/evm.invalid_event",
    "fix": "Send the full event signature. Mark indexed parameters with `indexed`.",
    "message": "The event definition is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
