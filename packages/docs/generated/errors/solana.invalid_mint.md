# `solana.invalid_mint`

<!-- Generated from code by snapfzz-docs 0.1.2 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Mint address is not valid.**

A Solana address is 32 bytes written in base58, 32 to 44 characters. The text is not valid base58 or decodes to another length.

## What to do

Copy the mint address from the launch transaction or an explorer, without spaces.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | solana |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "solana.invalid_mint",
    "docs": "https://snapfzz.com/docs/errors/solana.invalid_mint",
    "fix": "Copy the mint address from the launch transaction or an explorer, without spaces.",
    "message": "Mint address is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
