# `jobs.not_found`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Job not found.**

No job with this id belongs to the account of the key. A job of another account looks the same.

## What to do

Use the `job_id` from the 202 answer of the call that started the job.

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
    "code": "jobs.not_found",
    "docs": "https://snapfzz.com/docs/errors/jobs.not_found",
    "fix": "Use the `job_id` from the 202 answer of the call that started the job.",
    "message": "Job not found",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
