# `missing_key`

<!-- Generated from code by fnchain-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No API key was sent.**

The request has no `Authorization: Bearer` header.

## What to do

Send `Authorization: Bearer fnchain_live_...`. Create a key on the `/app/keys` page of the deployment's console; MCP clients can sign in with OAuth instead, and the CLI with `fnchain auth login`.

## Details

| | |
|---|---|
| Type | `unauthorized` |
| HTTP status | 401 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "missing_key",
    "docs": "/docs/errors/missing_key",
    "fix": "Send `Authorization: Bearer fnchain_live_...`. Create a key on the `/app/keys` page of the deployment's console; MCP clients can sign in with OAuth instead, and the CLI with `fnchain auth login`.",
    "message": "No API key was sent",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
