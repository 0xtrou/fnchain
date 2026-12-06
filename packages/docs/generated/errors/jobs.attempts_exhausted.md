# `jobs.attempts_exhausted`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The job did not finish after 3 attempts.**

The job was interrupted three times (a node did not answer, or the Worker restarted). It cost no credits.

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
    "code": "jobs.attempts_exhausted",
    "docs": "https://snapfzz.com/docs/errors/jobs.attempts_exhausted",
    "fix": "Run the job again.",
    "message": "The job did not finish after 3 attempts",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "job_failed"
  }
}
```
