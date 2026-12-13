# `billing.disabled`

<!-- Generated from code by fnchain-docs 0.1.6 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Billing is off on this deployment.**

This Fnchain deployment runs with billing off (the default for self-hosting, ADR-054): API calls are free and unmetered, and checkout, top-ups, plan changes, benefits, draws and the jackpot are not available.

## What to do

Nothing to buy: call the APIs directly. An operator who wants billing sets `billing.enabled` to true in the deploy config and redeploys.

## Details

| | |
|---|---|
| Type | `forbidden` |
| HTTP status | 403 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | billing |
| Since | 0.1.7 |

## Example

```json
{
  "error": {
    "code": "billing.disabled",
    "docs": "/docs/errors/billing.disabled",
    "fix": "Nothing to buy: call the APIs directly. An operator who wants billing sets `billing.enabled` to true in the deploy config and redeploys.",
    "message": "Billing is off on this deployment",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "forbidden"
  }
}
```
