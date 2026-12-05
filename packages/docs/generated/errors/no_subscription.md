# `no_subscription`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No active plan.**

This action needs an active LITE, PRO or MAX plan.

## What to do

Choose a plan in Billing.

## Details

| | |
|---|---|
| Type | `conflict` |
| HTTP status | 409 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "no_subscription",
    "docs": "https://platform.snapfzz.com/docs/errors/no_subscription",
    "fix": "Choose a plan in Billing.",
    "message": "No active plan",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
