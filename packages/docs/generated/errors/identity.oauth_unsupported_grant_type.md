# `identity.oauth_unsupported_grant_type`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Grant type is not supported.**

Only `authorization_code` and `refresh_token` are supported. The token endpoint answers with `error: unsupported_grant_type`.

## What to do

Use the authorization code flow with PKCE.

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
    "code": "identity.oauth_unsupported_grant_type",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.oauth_unsupported_grant_type",
    "fix": "Use the authorization code flow with PKCE.",
    "message": "Grant type is not supported",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
