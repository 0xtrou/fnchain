# `billing.webhook_signature_invalid`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Webhook signature is not valid.**

The webhook is missing its signature headers, is older than five minutes, or was not signed with our webhook secret.

## What to do

Check the webhook secret on the provider and on the Worker.

## Details

| | |
|---|---|
| Type | `unauthorized` |
| HTTP status | 401 |
| Retry unchanged | no |
| Credits charged | none |
| Raised by | billing |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "billing.webhook_signature_invalid",
    "docs": "https://platform.snapfzz.com/docs/errors/billing.webhook_signature_invalid",
    "fix": "Check the webhook secret on the provider and on the Worker.",
    "message": "Webhook signature is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "unauthorized"
  }
}
```
