# `invalid_version`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Version header is not valid.**

`Snapfzz-Version` must be a major version number such as `2` or `2.0.0`.

## What to do

Send a whole number, or leave the header out.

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
    "code": "invalid_version",
    "docs": "https://platform.snapfzz.com/docs/errors/invalid_version",
    "fix": "Send a whole number, or leave the header out.",
    "message": "Version header is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
