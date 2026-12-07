# `identity.approval_not_pending`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Approval request is already settled.**

The request was already approved, denied, used, cancelled, or it expired.

## What to do

File a new request if you still want the change.

## Details

| | |
|---|---|
| Type | `conflict` |
| HTTP status | 409 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.approval_not_pending",
    "docs": "https://snapfzz.com/docs/errors/identity.approval_not_pending",
    "fix": "File a new request if you still want the change.",
    "message": "Approval request is already settled",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
