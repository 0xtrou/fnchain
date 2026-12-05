# `billing.invalid_grant`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Grant is not valid.**

A grant needs a non-zero delta, a known bucket and a `ref` that makes it idempotent.

## What to do

Send delta, bucket (monthly, bonus or prepaid), reason and ref.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | billing |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "billing.invalid_grant",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.invalid_grant",
    "fix": "Send delta, bucket (monthly, bonus or prepaid), reason and ref.",
    "message": "Grant is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
