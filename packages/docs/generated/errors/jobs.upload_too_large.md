# `jobs.upload_too_large`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The upload is larger than 64 MB.**

One upload holds at most 64 MB.

## What to do

Split the list into several jobs.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 413 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | jobs |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "jobs.upload_too_large",
    "docs": "https://snapfzz.com/docs/errors/jobs.upload_too_large",
    "fix": "Split the list into several jobs.",
    "message": "The upload is larger than 64 MB",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
