# `agents.unknown_resource`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No such resource.**

The `resource` is not one of the live resources, such as `evm.tx`.

## What to do

Call list_resources (with a `query`) to find the resource name.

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
    "code": "agents.unknown_resource",
    "docs": "https://platform.snapfzz.com/docs/errors/agents.unknown_resource",
    "fix": "Call list_resources (with a `query`) to find the resource name.",
    "message": "No such resource",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
