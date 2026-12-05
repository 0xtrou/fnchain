# `agents.invalid_arguments`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Tool arguments are not valid.**

A tool argument is missing or has the wrong type. The `field` property names it.

## What to do

Send the arguments listed in the tool's input schema. Failed calls cost no credits.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | agents |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "agents.invalid_arguments",
    "docs": "https://platform.snapfzz.com/docs/errors/agents.invalid_arguments",
    "fix": "Send the arguments listed in the tool's input schema. Failed calls cost no credits.",
    "message": "Tool arguments are not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
