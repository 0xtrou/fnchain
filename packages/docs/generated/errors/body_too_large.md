# `body_too_large`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Request body is larger than 1 MB.**

Synchronous APIs accept bodies up to 1 MB (FR-GW-9).

## What to do

Send a smaller input, or use an upload for large inputs.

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
    "code": "body_too_large",
    "docs": "https://platform.snapfzz.com/docs/errors/body_too_large",
    "fix": "Send a smaller input, or use an upload for large inputs.",
    "message": "Request body is larger than 1 MB",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
