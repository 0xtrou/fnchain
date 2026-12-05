# `billing.invalid_cap`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Spending cap is not valid.**

The cap is overage credits allowed per period. It must be zero (no overage), a positive whole number, or null (no cap).

## What to do

Send cap_credits as a whole number of credits, or null.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | billing |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "billing.invalid_cap",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.invalid_cap",
    "fix": "Send cap_credits as a whole number of credits, or null.",
    "message": "Spending cap is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
