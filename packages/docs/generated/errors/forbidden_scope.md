# `forbidden_scope`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Connection lacks this scope.**

The OAuth connection was approved without the scope this call needs: `apis` to call APIs, `usage` to see credit balances, `pay_links` to receive payment links.

## What to do

Disconnect the app and connect it again, approving the scope.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "forbidden_scope",
    "docs": "https://snapfzz.com/docs/errors/forbidden_scope",
    "fix": "Disconnect the app and connect it again, approving the scope.",
    "message": "Connection lacks this scope",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
