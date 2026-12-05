# `job_failed`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Job failed.**

An asynchronous job did not finish. Its credits are refunded.

## What to do

Retry the job. If it keeps failing, contact support with the request id.

## Details

| | |
|---|---|
| Type | `job_failed` |
| HTTP status | 500 |
| Retry unchanged | yes, with backoff |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "job_failed",
    "docs": "https://platform.snapfzz.com/docs/errors/job_failed",
    "fix": "Retry the job. If it keeps failing, contact support with the request id.",
    "message": "Job failed",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "job_failed"
  }
}
```
