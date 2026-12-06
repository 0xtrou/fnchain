# `jobs.idempotency_conflict`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The Idempotency-Key was used for a different job.**

The same key was sent with another API or another input. A key stands for one job.

## What to do

Use a new key for a new job, or send the same input again to get the same job back.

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
    "code": "jobs.idempotency_conflict",
    "docs": "https://snapfzz.com/docs/errors/jobs.idempotency_conflict",
    "fix": "Use a new key for a new job, or send the same input again to get the same job back.",
    "message": "The Idempotency-Key was used for a different job",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
