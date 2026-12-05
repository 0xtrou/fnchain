# `feedback.ticket_not_found`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Feedback ticket not found.**

No ticket with this id belongs to the signed-in account. A ticket of another account looks the same.

## What to do

Pick a ticket from the list in Feedback.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | feedback |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "feedback.ticket_not_found",
    "docs": "https://snapfzz.com/docs/errors/feedback.ticket_not_found",
    "fix": "Pick a ticket from the list in Feedback.",
    "message": "Feedback ticket not found",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
