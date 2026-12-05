# `billing.pay_link_invalid`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Payment link is not valid.**

The link expired (links last 24 hours), was altered, or points to an account that no longer exists.

## What to do

Ask the agent or the sender for a new payment link.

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
    "code": "billing.pay_link_invalid",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.pay_link_invalid",
    "fix": "Ask the agent or the sender for a new payment link.",
    "message": "Payment link is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
