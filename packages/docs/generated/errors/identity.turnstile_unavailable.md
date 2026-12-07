# `identity.turnstile_unavailable`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Security check could not be verified.**

Cloudflare did not answer the check in time or answered with an error. The request is refused, never let through.

## What to do

Try again in a moment with a fresh check.

## Details

| | |
|---|---|
| Type | `upstream_unavailable` |
| HTTP status | 503 |
| Retry unchanged | yes, with backoff |
| Credits used | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.turnstile_unavailable",
    "docs": "https://snapfzz.com/docs/errors/identity.turnstile_unavailable",
    "fix": "Try again in a moment with a fresh check.",
    "message": "Security check could not be verified",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "upstream_unavailable"
  }
}
```
