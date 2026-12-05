# `evm.invalid_position`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Position is not valid.**

Collateral, debt or a threshold is zero or out of range, so no liquidation price exists.

## What to do

Send non-zero collateral and debt, and a liquidation threshold between 1 and 10000 basis points.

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
    "code": "evm.invalid_position",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.invalid_position",
    "fix": "Send non-zero collateral and debt, and a liquidation threshold between 1 and 10000 basis points.",
    "message": "Position is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
