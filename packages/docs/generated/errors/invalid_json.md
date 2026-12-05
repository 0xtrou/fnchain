# `invalid_json`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Request body is not valid JSON.**

The body could not be parsed as JSON, or it does not match the shape the endpoint expects.

## What to do

Send a JSON object with Content-Type: application/json. See the API reference for the input schema.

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
    "code": "invalid_json",
    "docs": "https://platform.snapfzz.com/docs/errors/invalid_json",
    "fix": "Send a JSON object with Content-Type: application/json. See the API reference for the input schema.",
    "message": "Request body is not valid JSON",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
