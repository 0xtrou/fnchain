# `route_not_found`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No API at this path.**

The method and path do not match any API in the catalog.

## What to do

Search the catalog (GET /v1/search) or check the path in the API reference.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "route_not_found",
    "docs": "https://platform.snapfzz.com/docs/errors/route_not_found",
    "fix": "Search the catalog (GET /v1/search) or check the path in the API reference.",
    "message": "No API at this path",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
