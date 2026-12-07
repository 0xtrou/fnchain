# `jobs.run_timeout`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The job ran too long.**

A job may compute for at most 15 minutes. This one was stopped and cost no credits.

## What to do

Split the input into smaller jobs.

## Details

| | |
|---|---|
| Type | `job_failed` |
| HTTP status | 500 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | jobs |
| Since | 0.1.4 |

## Example

```json
{
  "error": {
    "code": "jobs.run_timeout",
    "docs": "https://snapfzz.com/docs/errors/jobs.run_timeout",
    "fix": "Split the input into smaller jobs.",
    "message": "The job ran too long",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "job_failed"
  }
}
```
