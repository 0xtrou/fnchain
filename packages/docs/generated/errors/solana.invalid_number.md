# `solana.invalid_number`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Number is not a plain decimal.**

Supply, liquidity and valuation are decimal strings such as "1000000000" or "85.0". Exponents, separators, signs and values with more than 18 decimals are rejected.

## What to do

Send the number as a plain decimal string. The `field` property names the field.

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
    "code": "solana.invalid_number",
    "docs": "https://snapfzz.com/docs/errors/solana.invalid_number",
    "fix": "Send the number as a plain decimal string. The `field` property names the field.",
    "message": "Number is not a plain decimal",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
