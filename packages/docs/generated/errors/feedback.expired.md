# `feedback.expired`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Feedback link expired.**

Feedback links work for 7 days after the request.

## What to do

Make the call again and use the new response's feedback URL, or report through the dashboard.

## Details

| | |
|---|---|
| Type | `gone` |
| HTTP status | 410 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | feedback |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "feedback.expired",
    "docs": "https://platform.snapfzz.com/docs/errors/feedback.expired",
    "fix": "Make the call again and use the new response's feedback URL, or report through the dashboard.",
    "message": "Feedback link expired",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "gone"
  }
}
```
