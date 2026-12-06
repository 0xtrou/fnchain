# `solana.mint_not_found`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Mint account not found.**

No SPL Token or Token-2022 mint exists at this address on mainnet, so supply and authorities could not be read.

## What to do

Check the address. A token launched seconds ago may need a moment to be visible; retry, or send supply and both authority flags yourself.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | solana |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "solana.mint_not_found",
    "docs": "https://snapfzz.com/docs/errors/solana.mint_not_found",
    "fix": "Check the address. A token launched seconds ago may need a moment to be visible; retry, or send supply and both authority flags yourself.",
    "message": "Mint account not found",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
