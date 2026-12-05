# `invalid_input`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Input is not valid.**

A field is missing, has the wrong type, or has a value the API does not accept. The `field` property names it.

## What to do

Fix the named field and send the request again. Failed calls cost no credits.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "invalid_input",
    "docs": "https://platform.snapfzz.com/docs/errors/invalid_input",
    "fix": "Fix the named field and send the request again. Failed calls cost no credits.",
    "message": "Input is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
