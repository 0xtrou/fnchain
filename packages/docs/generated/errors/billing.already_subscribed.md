# `billing.already_subscribed`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Already on this plan.**

The account already has an active subscription to this plan and billing period.

## What to do

Pick another plan or billing period, or top up credits instead.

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
    "code": "billing.already_subscribed",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.already_subscribed",
    "fix": "Pick another plan or billing period, or top up credits instead.",
    "message": "Already on this plan",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
