# `evm.insufficient_liquidity`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Pool cannot fill this amount.**

The requested output is equal to or larger than what the pool holds.

## What to do

Ask for a smaller output, or split the trade across pools.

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
    "code": "evm.insufficient_liquidity",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.insufficient_liquidity",
    "fix": "Ask for a smaller output, or split the trade across pools.",
    "message": "Pool cannot fill this amount",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
