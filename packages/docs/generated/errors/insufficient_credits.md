# `insufficient_credits`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Not enough credits.**

The balance (plan credits, bonus and top-ups) does not cover this call. There is no overage: the call is refused and costs nothing. Test keys use the separate test balance.

## What to do

Open `pay_url` to upgrade or top up in one step. Top-ups never expire. The next call succeeds once the payment is done.

## Details

| | |
|---|---|
| Type | `insufficient_credits` |
| HTTP status | 402 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | platform |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "insufficient_credits",
    "docs": "https://snapfzz.com/docs/errors/insufficient_credits",
    "fix": "Open `pay_url` to upgrade or top up in one step. Top-ups never expire. The next call succeeds once the payment is done.",
    "message": "Not enough credits",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "insufficient_credits"
  }
}
```
