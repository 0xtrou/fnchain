# `route_not_found`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No API at this path.**

The method and path do not match any API in the catalog.

## What to do

Find the API with `GET https://api.snapfzz.com/v1/search?q=<words>` (no key needed), or check the path at https://snapfzz.com/docs/api.

## Details

| | |
|---|---|
| Type | `not_found` |
| HTTP status | 404 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "route_not_found",
    "docs": "https://snapfzz.com/docs/errors/route_not_found",
    "fix": "Find the API with `GET https://api.snapfzz.com/v1/search?q=<words>` (no key needed), or check the path at https://snapfzz.com/docs/api.",
    "message": "No API at this path",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
