# `identity.session_required`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Sign in on the website for this.**

Approving requests, connecting apps and adding passkeys are only done signed in on the website, never with a CLI token.

## What to do

Open the console in your browser and do it there.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.session_required",
    "docs": "https://snapfzz.com/docs/errors/identity.session_required",
    "fix": "Open the console in your browser and do it there.",
    "message": "Sign in on the website for this",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
