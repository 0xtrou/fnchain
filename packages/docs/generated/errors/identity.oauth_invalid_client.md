# `identity.oauth_invalid_client`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**OAuth client is not known.**

The `client_id` was never registered and is not a reachable client metadata document. The token endpoint answers with `error: invalid_client`.

## What to do

Register the client at the registration endpoint, or use an https client metadata URL.

## Details

| | |
|---|---|
| Type | `unauthorized` |
| HTTP status | 401 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.oauth_invalid_client",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.oauth_invalid_client",
    "fix": "Register the client at the registration endpoint, or use an https client metadata URL.",
    "message": "OAuth client is not known",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
