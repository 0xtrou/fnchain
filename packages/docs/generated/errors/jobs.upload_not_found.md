# `jobs.upload_not_found`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Upload not found.**

No upload with this id belongs to the account, or it expired (uploads are kept for 24 hours).

## What to do

Upload the file again with `POST /v1/uploads` and use the new `upload_id`.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | jobs |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "jobs.upload_not_found",
    "docs": "https://snapfzz.com/docs/errors/jobs.upload_not_found",
    "fix": "Upload the file again with `POST /v1/uploads` and use the new `upload_id`.",
    "message": "Upload not found",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
