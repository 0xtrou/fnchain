# `identity.oauth_invalid_request`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**OAuth request is malformed.**

A required OAuth parameter is missing or repeated, or has a value that is not allowed. The token endpoint answers with `error: invalid_request`.

## What to do

Send every parameter the OAuth 2.1 flow requires, form-urlencoded, once.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.oauth_invalid_request",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.oauth_invalid_request",
    "fix": "Send every parameter the OAuth 2.1 flow requires, form-urlencoded, once.",
    "message": "OAuth request is malformed",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
