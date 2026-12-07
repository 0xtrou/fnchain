# `jobs.hold_expired`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The job waited too long.**

The job stayed in the queue longer than its credits could be held (2 hours), so they were released and the job did not run. It cost no credits.

## What to do

Run the job again.

## Details

| | |
|---|---|
| Type | `job_failed` |
| HTTP status | 500 |
| Retry unchanged | yes, with backoff |
| Credits used | none |
| Raised by | jobs |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "jobs.hold_expired",
    "docs": "https://snapfzz.com/docs/errors/jobs.hold_expired",
    "fix": "Run the job again.",
    "message": "The job waited too long",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "job_failed"
  }
}
```
