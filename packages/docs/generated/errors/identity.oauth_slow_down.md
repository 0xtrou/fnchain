# `identity.oauth_slow_down`

<!-- Generated from code by snapfzz-docs 0.1.4 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Polling too fast.**

Device sign-in: the token endpoint was polled before `interval` seconds passed.

## What to do

Add 5 seconds to the interval and poll again.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | yes, with backoff |
| Credits used | none |
| Raised by | identity |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "identity.oauth_slow_down",
    "docs": "https://snapfzz.com/docs/errors/identity.oauth_slow_down",
    "fix": "Add 5 seconds to the interval and poll again.",
    "message": "Polling too fast",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "invalid_input"
  }
}
```
