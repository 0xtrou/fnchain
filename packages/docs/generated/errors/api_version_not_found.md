# `api_version_not_found`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No such version of this API.**

The `Snapfzz-Version` header (or MCP `version`) names a major version this API does not have.

## What to do

Remove the header to get the default version, or pick a live major from the API reference.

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
    "code": "api_version_not_found",
    "docs": "https://platform.snapfzz.com/docs/errors/api_version_not_found",
    "fix": "Remove the header to get the default version, or pick a live major from the API reference.",
    "message": "No such version of this API",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
