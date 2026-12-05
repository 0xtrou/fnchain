# `agents.unknown_version`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**No such version.**

The action has no live version with this major number.

## What to do

Leave `version` out for the default, or use one of the majors listed by list_resource_actions.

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
    "code": "agents.unknown_version",
    "docs": "https://platform.snapfzz.com/docs/errors/agents.unknown_version",
    "fix": "Leave `version` out for the default, or use one of the majors listed by list_resource_actions.",
    "message": "No such version",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
