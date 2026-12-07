# `jobs.queue_unavailable`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The job could not be queued.**

The queue did not accept the job. It was not charged.

## What to do

Try again in a moment.

## Details

| | |
|---|---|
| Type | `upstream_unavailable` |
| HTTP status | 503 |
| Retry unchanged | yes, with backoff |
| Credits used | none |
| Raised by | jobs |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "jobs.queue_unavailable",
    "docs": "https://snapfzz.com/docs/errors/jobs.queue_unavailable",
    "fix": "Try again in a moment.",
    "message": "The job could not be queued",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "upstream_unavailable"
  }
}
```
