# `billing.benefit_unavailable`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Benefit cannot be picked yet.**

The benefit is listed but the server does not apply its effect yet, or the id does not exist.

## What to do

Pick a benefit marked available in GET /v1/pricing.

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
    "code": "billing.benefit_unavailable",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.benefit_unavailable",
    "fix": "Pick a benefit marked available in GET /v1/pricing.",
    "message": "Benefit cannot be picked yet",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
