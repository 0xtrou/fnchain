# `billing.topup_out_of_range`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Top-up amount is not allowed.**

A top-up must be between the minimum and the maximum, in whole steps. The limits are in `topup` of the pricing config.

## What to do

Send a credits amount inside the limits, in multiples of the step.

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
    "code": "billing.topup_out_of_range",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.topup_out_of_range",
    "fix": "Send a credits amount inside the limits, in multiples of the step.",
    "message": "Top-up amount is not allowed",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
