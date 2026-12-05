# `identity.magic_link_invalid`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Sign-in link is not valid.**

The link expired (links last 15 minutes), was already used, or was not issued by us.

## What to do

Request a new sign-in link.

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
    "code": "identity.magic_link_invalid",
    "docs": "https://platform.snapfzz.com/docs/errors/identity.magic_link_invalid",
    "fix": "Request a new sign-in link.",
    "message": "Sign-in link is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
