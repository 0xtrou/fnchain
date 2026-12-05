# `billing.webhook_payload_invalid`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Webhook payload is not understood.**

The webhook body is not JSON or does not carry the fields the handler needs.

## What to do

Check the event type and the metadata sent with the checkout.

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
    "code": "billing.webhook_payload_invalid",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.webhook_payload_invalid",
    "fix": "Check the event type and the metadata sent with the checkout.",
    "message": "Webhook payload is not understood",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
