# `jobs.result_not_ready`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The job has no result yet.**

The job is queued or running, or it ended without a result (failed or cancelled).

## What to do

Poll `GET /v1/jobs/{id}` until `status` is `succeeded`, then read the result.

## Details

| | |
|---|---|
| Type | `conflict` |
| HTTP status | 409 |
| Retry unchanged | yes, with backoff |
| Credits used | none |
| Raised by | jobs |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "jobs.result_not_ready",
    "docs": "https://snapfzz.com/docs/errors/jobs.result_not_ready",
    "fix": "Poll `GET /v1/jobs/{id}` until `status` is `succeeded`, then read the result.",
    "message": "The job has no result yet",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "conflict"
  }
}
```
