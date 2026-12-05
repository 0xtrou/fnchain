# `billing.checkout_unavailable`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Checkout is not available.**

The payment provider did not create a checkout, or no product is configured for this purchase.

## What to do

Retry in a moment. If it keeps failing, contact support with the request id.

## Details

| | |
|---|---|
| Type | `upstream_unavailable` |
| HTTP status | 503 |
| Retry unchanged | yes, with backoff |
| Credits charged | none |
| Raised by | billing |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "billing.checkout_unavailable",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.checkout_unavailable",
    "fix": "Retry in a moment. If it keeps failing, contact support with the request id.",
    "message": "Checkout is not available",
    "request_id": "req_0190…",
    "retryable": true,
    "type": "upstream_unavailable"
  }
}
```
