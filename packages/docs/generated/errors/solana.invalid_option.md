# `solana.invalid_option`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**A render option is out of range.**

An option such as scale, a percentage or a text length is outside its allowed range.

## What to do

Use scale 1 or 2, percentages from 0 to 100 and short text. The `field` property names the option.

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
    "code": "solana.invalid_option",
    "docs": "https://snapfzz.com/docs/errors/solana.invalid_option",
    "fix": "Use scale 1 or 2, percentages from 0 to 100 and short text. The `field` property names the option.",
    "message": "A render option is out of range",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
