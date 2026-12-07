# `identity.device_code_invalid`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**That code is not valid.**

The code is mistyped, expired (codes last 15 minutes), or was already answered.

## What to do

Check the code in your terminal, or run `snapfzz auth login` again for a new one.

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
    "code": "identity.device_code_invalid",
    "docs": "https://snapfzz.com/docs/errors/identity.device_code_invalid",
    "fix": "Check the code in your terminal, or run `snapfzz auth login` again for a new one.",
    "message": "That code is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
