# `util.invalid_decimal`

<!-- Generated from code by snapfzz-docs 0.1.1 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Number is not a plain decimal.**

Prices, amounts and PnL are decimal strings such as "142.30" or "-12840.55". Exponents, separators, hex and empty strings are rejected, and so are values with more than 18 decimals.

## What to do

Send the number as a plain decimal string. The `field` property names the field.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | util |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "util.invalid_decimal",
    "docs": "https://snapfzz.com/docs/errors/util.invalid_decimal",
    "fix": "Send the number as a plain decimal string. The `field` property names the field.",
    "message": "Number is not a plain decimal",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
