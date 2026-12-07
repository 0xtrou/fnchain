# `identity.oauth_access_denied`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Sign-in was declined.**

Device sign-in: the person denied the request on the website.

## What to do

Start the sign-in again if this was a mistake.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.oauth_access_denied",
    "docs": "https://snapfzz.com/docs/errors/identity.oauth_access_denied",
    "fix": "Start the sign-in again if this was a mistake.",
    "message": "Sign-in was declined",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
