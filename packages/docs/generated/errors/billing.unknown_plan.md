# `billing.unknown_plan`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No such plan.**

The plan id is not one of lite, pro or max.

## What to do

Use a plan id from GET /v1/pricing.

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
    "code": "billing.unknown_plan",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.unknown_plan",
    "fix": "Use a plan id from GET /v1/pricing.",
    "message": "No such plan",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
