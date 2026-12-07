# `identity.approval_required`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Approval required.**

This change came from the Snapfzz CLI and needs your approval on the website first. The CLI files the request and waits for you.

## What to do

Run the command again and approve the request on the page it opens, or approve it under Approvals in the console.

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
    "code": "identity.approval_required",
    "docs": "https://snapfzz.com/docs/errors/identity.approval_required",
    "fix": "Run the command again and approve the request on the page it opens, or approve it under Approvals in the console.",
    "message": "Approval required",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
