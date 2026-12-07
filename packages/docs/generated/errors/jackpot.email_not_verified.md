# `jackpot.email_not_verified`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Verify your email to spin.**

Only accounts with a verified email address can spin the free jackpot.

## What to do

Sign in with an email link, or with Google, Apple or X using a verified email.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | billing |
| Since | 0.1.4 |

## Example

```json
{
  "error": {
    "code": "jackpot.email_not_verified",
    "docs": "https://snapfzz.com/docs/errors/jackpot.email_not_verified",
    "fix": "Sign in with an email link, or with Google, Apple or X using a verified email.",
    "message": "Verify your email to spin",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
