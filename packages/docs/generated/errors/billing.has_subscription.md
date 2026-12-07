# `billing.has_subscription`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Change the plan you have.**

The account already has a plan, so a new checkout would start a second subscription. A plan change keeps one subscription: an upgrade applies now and charges the prorated difference, a downgrade starts at the next renewal.

## What to do

Use POST /v1/billing/plan-change with the same plan_id and billing. GET /v1/billing/plan-change/quote shows the price first.

## Details

| | |
|---|---|
| Type | `conflict` |
| HTTP status | 409 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | billing |
| Since | 0.1.5 |

## Example

```json
{
  "error": {
    "code": "billing.has_subscription",
    "docs": "https://snapfzz.com/docs/errors/billing.has_subscription",
    "fix": "Use POST /v1/billing/plan-change with the same plan_id and billing. GET /v1/billing/plan-change/quote shows the price first.",
    "message": "Change the plan you have",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
