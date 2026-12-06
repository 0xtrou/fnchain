# `local_tool`

<!-- Generated from code by snapfzz-docs 0.1.2 (packages/docs). Do not edit: run `bun run docs:build`. -->

**This tool runs in the CLI.**

The API is a local tool: it runs on your own machine through the Snapfzz CLI and is free. It is not served over HTTP.

## What to do

Install the CLI and run the command named in the API reference, for example `snapfzz salt create2`. No credits were used.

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
    "code": "local_tool",
    "docs": "https://snapfzz.com/docs/errors/local_tool",
    "fix": "Install the CLI and run the command named in the API reference, for example `snapfzz salt create2`. No credits were used.",
    "message": "This tool runs in the CLI",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "not_found"
  }
}
```
