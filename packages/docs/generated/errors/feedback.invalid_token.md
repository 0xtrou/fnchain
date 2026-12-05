# `feedback.invalid_token`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Feedback link is not valid.**

The token in the feedback URL is malformed, was not issued by us, or was altered.

## What to do

Use the `X-Feedback-Url` header (or `error.feedback_url`) of the response you want to report, unchanged.

## Details

| | |
|---|---|
| Type | `unauthorized` |
| HTTP status | 401 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | feedback |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "feedback.invalid_token",
    "docs": "https://platform.snapfzz.com/docs/errors/feedback.invalid_token",
    "fix": "Use the `X-Feedback-Url` header (or `error.feedback_url`) of the response you want to report, unchanged.",
    "message": "Feedback link is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
