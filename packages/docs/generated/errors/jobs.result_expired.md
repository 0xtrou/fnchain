# `jobs.result_expired`

<!-- Generated from code by snapfzz-docs 0.1.2 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The result was deleted.**

Results are kept for 7 days after the job finished (FR-JOB-8).

## What to do

Run the job again.

## Details

| | |
|---|---|
| Type | `gone` |
| HTTP status | 410 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | jobs |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "jobs.result_expired",
    "docs": "https://snapfzz.com/docs/errors/jobs.result_expired",
    "fix": "Run the job again.",
    "message": "The result was deleted",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "gone"
  }
}
```
