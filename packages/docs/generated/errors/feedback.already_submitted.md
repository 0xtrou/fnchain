# `feedback.already_submitted`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Feedback already sent for this request.**

A feedback URL works once. A report for this request is already stored.

## What to do

Make the call again to get a new feedback URL if you have another report.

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
    "code": "feedback.already_submitted",
    "docs": "https://platform.snapfzz.com/docs/errors/feedback.already_submitted",
    "fix": "Make the call again to get a new feedback URL if you have another report.",
    "message": "Feedback already sent for this request",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
