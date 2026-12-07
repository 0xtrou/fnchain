# `identity.disposable_email`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No free test credits for a disposable email address.**

The account's email is at a disposable email provider. It can sign in, buy a plan or top-up and use live keys, but it gets no free test credits, so it cannot create test keys.

## What to do

Create a live key, or sign in with a permanent email address.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | identity |
| Since | 0.1.4 |

## Example

```json
{
  "error": {
    "code": "identity.disposable_email",
    "docs": "https://snapfzz.com/docs/errors/identity.disposable_email",
    "fix": "Create a live key, or sign in with a permanent email address.",
    "message": "No free test credits for a disposable email address",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
