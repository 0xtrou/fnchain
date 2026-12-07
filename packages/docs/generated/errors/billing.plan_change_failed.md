# `billing.plan_change_failed`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Plan change did not go through.**

The payment provider did not change the subscription. For an upgrade this is usually a declined card: nothing was charged and the plan stays as it was.

## What to do

Check the card in the billing portal and try again. If it keeps failing, contact support with the request id.

## Details

| | |
|---|---|
| Type | `upstream_unavailable` |
| HTTP status | 503 |
| Retry unchanged | yes, with backoff |
| Credits used | none |
| Raised by | billing |
| Since | 0.1.5 |

## Example

```json
{
  "error": {
    "code": "billing.plan_change_failed",
    "docs": "https://snapfzz.com/docs/errors/billing.plan_change_failed",
    "fix": "Check the card in the billing portal and try again. If it keeps failing, contact support with the request id.",
    "message": "Plan change did not go through",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "upstream_unavailable"
  }
}
```
