# `jobs.upload_quota`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Too many uploaded bytes are waiting.**

An account can hold at most 512 MB of uploads that have not expired. Uploads are kept for 24 hours and are free, so the total is capped.

## What to do

Wait for older uploads to expire, or start the jobs that use them and upload the next files later.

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
    "code": "jobs.upload_quota",
    "docs": "https://snapfzz.com/docs/errors/jobs.upload_quota",
    "fix": "Wait for older uploads to expire, or start the jobs that use them and upload the next files later.",
    "message": "Too many uploaded bytes are waiting",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "rate_limited"
  }
}
```
