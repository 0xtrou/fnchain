# `billing.too_many_benefits`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**More benefits than slots.**

The selection has more benefits than the plan has slots (plus slots won from draws).

## What to do

Pick fewer benefits, or upgrade for more slots.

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
    "code": "billing.too_many_benefits",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.too_many_benefits",
    "fix": "Pick fewer benefits, or upgrade for more slots.",
    "message": "More benefits than slots",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
