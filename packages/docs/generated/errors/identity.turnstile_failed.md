# `identity.turnstile_failed`

<!-- Generated from code by snapfzz-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Security check failed.**

Starting a sign-in needs a Cloudflare Turnstile check. The token was missing, expired (tokens last 5 minutes), already used, issued for another site or action, or rejected by Cloudflare. A token works once.

## What to do

Reload the page, complete the security check and send the form again.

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
    "code": "identity.turnstile_failed",
    "docs": "https://snapfzz.com/docs/errors/identity.turnstile_failed",
    "fix": "Reload the page, complete the security check and send the form again.",
    "message": "Security check failed",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
