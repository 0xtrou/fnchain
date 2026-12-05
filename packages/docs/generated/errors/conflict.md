# `conflict`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Conflicts with the current state.**

The request is valid but cannot be applied now, for example a second benefit change in one period.

## What to do

Read the current state and try a different change.

## Details

| | |
|---|---|
| Type | `conflict` |
| HTTP status | 409 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "conflict",
    "docs": "https://platform.snapfzz.com/docs/errors/conflict",
    "fix": "Read the current state and try a different change.",
    "message": "Conflicts with the current state",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "conflict"
  }
}
```
