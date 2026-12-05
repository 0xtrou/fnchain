# `spending_cap_reached`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Spending cap reached.**

The account's hard spending cap stops overage at this point (FR-CR-6).

## What to do

Raise or remove the cap in Billing, or wait for the next period.

## Details

| | |
|---|---|
| Type | `insufficient_credits` |
| HTTP status | 402 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "spending_cap_reached",
    "docs": "https://platform.snapfzz.com/docs/errors/spending_cap_reached",
    "fix": "Raise or remove the cap in Billing, or wait for the next period.",
    "message": "Spending cap reached",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "insufficient_credits"
  }
}
```
