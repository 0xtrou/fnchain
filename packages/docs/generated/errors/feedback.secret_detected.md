# `feedback.secret_detected`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Report contains something that looks like a secret.**

The text has an API key, session token, private key, seed phrase or similar. We never accept or store those (ADR-006). The report or reply was not saved. A feedback link still works after a rejected report.

## What to do

Remove the secret from `message`, `expected` or `body`, then send it again. Describe the problem without credentials.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | feedback |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "feedback.secret_detected",
    "docs": "https://snapfzz.com/docs/errors/feedback.secret_detected",
    "fix": "Remove the secret from `message`, `expected` or `body`, then send it again. Describe the problem without credentials.",
    "message": "Report contains something that looks like a secret",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
