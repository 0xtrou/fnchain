# `billing.benefit_change_used`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Benefits already changed this period.**

The selection can be changed once per billing period (FR-BN-2).

## What to do

Wait for the next renewal, or change plan.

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
    "code": "billing.benefit_change_used",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.benefit_change_used",
    "fix": "Wait for the next renewal, or change plan.",
    "message": "Benefits already changed this period",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
