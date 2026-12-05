# `billing.dev_payments_off`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Dev payments are off.**

The dev payment provider only runs when DEV_PAYMENTS=1.

## What to do

Use the real checkout URL.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | billing |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "billing.dev_payments_off",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.dev_payments_off",
    "fix": "Use the real checkout URL.",
    "message": "Dev payments are off",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
