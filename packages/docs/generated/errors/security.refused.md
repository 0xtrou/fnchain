# `security.refused`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Request refused.**

The path asks for something no Snapfzz service serves, such as a configuration file or another server's admin page.

## What to do

Call a documented endpoint. See the API reference.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | security |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "security.refused",
    "docs": "https://snapfzz.com/docs/errors/security.refused",
    "fix": "Call a documented endpoint. See the API reference.",
    "message": "Request refused",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
