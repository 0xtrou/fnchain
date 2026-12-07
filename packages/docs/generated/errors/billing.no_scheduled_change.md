# `billing.no_scheduled_change`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No plan change is scheduled.**

There is no downgrade waiting for the next renewal, so there is nothing to cancel.

## What to do

Check `scheduled_change` in GET /v1/billing.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | billing |
| Since | 0.1.5 |

## Example

```json
{
  "error": {
    "code": "billing.no_scheduled_change",
    "docs": "https://snapfzz.com/docs/errors/billing.no_scheduled_change",
    "fix": "Check `scheduled_change` in GET /v1/billing.",
    "message": "No plan change is scheduled",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
