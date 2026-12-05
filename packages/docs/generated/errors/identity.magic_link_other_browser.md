# `identity.magic_link_other_browser`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Sign-in link opened in another browser.**

A sign-in link only works in the browser that asked for it, so a link someone else sends you cannot sign you into their account.

## What to do

Open the link in the browser where you asked for it, or ask for a new link in this one.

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
    "code": "identity.magic_link_other_browser",
    "docs": "https://snapfzz.com/docs/errors/identity.magic_link_other_browser",
    "fix": "Open the link in the browser where you asked for it, or ask for a new link in this one.",
    "message": "Sign-in link opened in another browser",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
