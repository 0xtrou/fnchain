# `security.banned`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Access blocked.**

The address, client, email or account is blocked by the Snapfzz team. Requests are refused until the block is lifted.

## What to do

If you think this is a mistake, write to the Snapfzz team from another channel and include the request id.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | security |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "security.banned",
    "docs": "https://snapfzz.com/docs/errors/security.banned",
    "fix": "If you think this is a mistake, write to the Snapfzz team from another channel and include the request id.",
    "message": "Access blocked",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
