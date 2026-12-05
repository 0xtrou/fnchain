# `identity.oauth_invalid_scope`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Scope is not supported.**

A requested scope is not one of `apis`, `usage`, `pay_links`, `mcp` or `offline_access`, or a refresh asks for more than was granted.

## What to do

Ask only for supported scopes.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.oauth_invalid_scope",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.oauth_invalid_scope",
    "fix": "Ask only for supported scopes.",
    "message": "Scope is not supported",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
