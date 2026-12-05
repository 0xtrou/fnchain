# `identity.oauth_invalid_client_metadata`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Client metadata is not valid.**

The registration body or the client metadata document is missing `redirect_uris`, has a bad `client_id`, or asks for a grant or auth method we do not support (public clients only).

## What to do

Send `redirect_uris` and `token_endpoint_auth_method: none`.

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
    "code": "identity.oauth_invalid_client_metadata",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.oauth_invalid_client_metadata",
    "fix": "Send `redirect_uris` and `token_endpoint_auth_method: none`.",
    "message": "Client metadata is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
