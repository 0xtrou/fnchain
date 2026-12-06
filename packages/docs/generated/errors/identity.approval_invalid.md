# `identity.approval_invalid`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Approval cannot be used.**

The approval is not approved yet, was denied, expired, was already used, or was for a different change.

## What to do

File a new request for exactly this change and approve it.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.approval_invalid",
    "docs": "https://snapfzz.com/docs/errors/identity.approval_invalid",
    "fix": "File a new request for exactly this change and approve it.",
    "message": "Approval cannot be used",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
