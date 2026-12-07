# `jobs.not_cancellable`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The job can no longer be cancelled.**

Only a queued job can be cancelled. A running or finished job cannot.

## What to do

Wait for the job to finish. A failed job costs no credits.

## Details

| | |
|---|---|
| Type | `conflict` |
| HTTP status | 409 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | jobs |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "jobs.not_cancellable",
    "docs": "https://snapfzz.com/docs/errors/jobs.not_cancellable",
    "fix": "Wait for the job to finish. A failed job costs no credits.",
    "message": "The job can no longer be cancelled",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
