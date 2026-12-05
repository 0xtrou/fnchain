# `billing.reservation_not_found`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Reservation not found.**

The reservation was already committed or released, or expired after 60 seconds and was released by the alarm.

## What to do

Nothing to do: an expired reservation costs no credits.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | billing |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "billing.reservation_not_found",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.reservation_not_found",
    "fix": "Nothing to do: an expired reservation costs no credits.",
    "message": "Reservation not found",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
