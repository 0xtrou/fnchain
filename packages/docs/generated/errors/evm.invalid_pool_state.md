# `evm.invalid_pool_state`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Pool state is not valid.**

Reserves or liquidity are zero, a price is outside the Uniswap v3 range, the fee is out of range, or the price limit is on the wrong side of the current price.

## What to do

Read the pool state again (reserves, or slot0 and liquidity) and send it unchanged.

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
    "code": "evm.invalid_pool_state",
    "docs": "https://platform.snapfzz.com/docs/errors/evm.invalid_pool_state",
    "fix": "Read the pool state again (reserves, or slot0 and liquidity) and send it unchanged.",
    "message": "Pool state is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
