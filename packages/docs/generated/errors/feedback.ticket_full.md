# `feedback.ticket_full`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Ticket has too many messages.**

A ticket holds at most 200 messages. Longer conversations belong in a new report.

## What to do

Send a new report through the feedback URL of a later response.

## Details

| | |
|---|---|
| Type | `conflict` |
| HTTP status | 409 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | feedback |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "feedback.ticket_full",
    "docs": "https://snapfzz.com/docs/errors/feedback.ticket_full",
    "fix": "Send a new report through the feedback URL of a later response.",
    "message": "Ticket has too many messages",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
