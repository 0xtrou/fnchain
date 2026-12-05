# `identity.oauth_invalid_grant`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Authorization code or refresh token is not valid.**

The code or refresh token expired, was already used, was revoked, or does not match the client, redirect or PKCE verifier. The token endpoint answers with `error: invalid_grant`.

## What to do

Start the authorization again from the app.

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
    "code": "identity.oauth_invalid_grant",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.oauth_invalid_grant",
    "fix": "Start the authorization again from the app.",
    "message": "Authorization code or refresh token is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
