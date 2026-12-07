# `jobs.too_many_active`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Too many jobs are waiting or running.**

An account can have at most 50 jobs queued or running at once.

## What to do

Wait for some jobs to finish, then submit again. The call cost no credits.

## Details

| | |
|---|---|
| Type | `rate_limited` |
| HTTP status | 429 |
| Retry unchanged | yes, with backoff |
| Credits used | none |
| Raised by | jobs |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "jobs.too_many_active",
    "docs": "https://snapfzz.com/docs/errors/jobs.too_many_active",
    "fix": "Wait for some jobs to finish, then submit again. The call cost no credits.",
    "message": "Too many jobs are waiting or running",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "rate_limited"
  }
}
```
