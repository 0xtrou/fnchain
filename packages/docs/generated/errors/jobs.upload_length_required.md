# `jobs.upload_length_required`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The upload has no Content-Length.**

An upload must declare its size, so that it can be refused before it is read.

## What to do

Send the file as the request body with a Content-Length header (curl --data-binary does).

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | jobs |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "jobs.upload_length_required",
    "docs": "https://snapfzz.com/docs/errors/jobs.upload_length_required",
    "fix": "Send the file as the request body with a Content-Length header (curl --data-binary does).",
    "message": "The upload has no Content-Length",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
