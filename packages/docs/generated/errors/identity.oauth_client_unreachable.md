# `identity.oauth_client_unreachable`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Client metadata document could not be fetched.**

The https `client_id` URL did not answer with a JSON document within 5 seconds, or points to a private address.

## What to do

Host the metadata document on a public https URL and try again.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | yes, with backoff |
| Credits charged | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.oauth_client_unreachable",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.oauth_client_unreachable",
    "fix": "Host the metadata document on a public https URL and try again.",
    "message": "Client metadata document could not be fetched",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "invalid_input"
  }
}
```
