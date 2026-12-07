# `util.invalid_document`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Document data is not valid.**

An invoice, statement or receipt has a missing or inconsistent field: no line items, a total that does not equal the sum of its lines, an unknown currency format or text that is too long.

## What to do

Fix the field named in `field`. Amounts are decimal strings in the currency's own unit and totals are checked to the last digit.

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
    "code": "util.invalid_document",
    "docs": "https://snapfzz.com/docs/errors/util.invalid_document",
    "fix": "Fix the field named in `field`. Amounts are decimal strings in the currency's own unit and totals are checked to the last digit.",
    "message": "Document data is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
