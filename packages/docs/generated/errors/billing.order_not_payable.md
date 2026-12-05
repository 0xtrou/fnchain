# `billing.order_not_payable`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Order cannot be paid.**

The order is already paid, failed or expired.

## What to do

Start a new checkout.

## Details

| | |
|---|---|
| Type | `conflict` |
| HTTP status | 409 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | billing |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "billing.order_not_payable",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.order_not_payable",
    "fix": "Start a new checkout.",
    "message": "Order cannot be paid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
