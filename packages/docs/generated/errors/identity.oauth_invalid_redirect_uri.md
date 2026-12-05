# `identity.oauth_invalid_redirect_uri`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Redirect URI is not allowed.**

Redirect URIs must be https, or http on a loopback address (localhost, 127.0.0.1, [::1]), and must not carry a fragment or credentials. Dynamic registration answers with `error: invalid_redirect_uri`.

## What to do

Use an https redirect URI or a loopback one.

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
    "code": "identity.oauth_invalid_redirect_uri",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.oauth_invalid_redirect_uri",
    "fix": "Use an https redirect URI or a loopback one.",
    "message": "Redirect URI is not allowed",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
