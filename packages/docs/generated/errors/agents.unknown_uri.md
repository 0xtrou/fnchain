# `agents.unknown_uri`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No resource at this URI.**

`resources/read` or `skills/get` named a URI this server does not serve. Comes back as a JSON-RPC error with this object in `data.error`.

## What to do

Call resources/list (or skills/list) and use one of the listed URIs, such as `snapfzz://catalog`.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | agents |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "agents.unknown_uri",
    "docs": "https://snapfzz.com/docs/errors/agents.unknown_uri",
    "fix": "Call resources/list (or skills/list) and use one of the listed URIs, such as `snapfzz://catalog`.",
    "message": "No resource at this URI",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
