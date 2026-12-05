# `agents.unknown_action`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No such action.**

The resource exists but has no action with this name.

## What to do

Call list_resource_actions for the resource and use one of its action names.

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
    "code": "agents.unknown_action",
    "docs": "https://platform.snapfzz.com/docs/errors/agents.unknown_action",
    "fix": "Call list_resource_actions for the resource and use one of its action names.",
    "message": "No such action",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
