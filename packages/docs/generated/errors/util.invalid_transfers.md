# `util.invalid_transfers`

<!-- Generated from code by snapfzz-docs 0.1.0 (packages/docs). Do not edit: run `bun run docs:build`. -->

**Transfers cannot be drawn.**

A flow diagram needs 1 to 200 transfers between at most 60 addresses. Each transfer has a from, a to, a positive amount and an asset. When the transfers use more than one asset, every transfer needs a usd value so the bands can be compared.

## What to do

Send fewer transfers, or merge small ones into one. Add `usd` to every transfer when you mix assets.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | util |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "util.invalid_transfers",
    "docs": "https://snapfzz.com/docs/errors/util.invalid_transfers",
    "fix": "Send fewer transfers, or merge small ones into one. Add `usd` to every transfer when you mix assets.",
    "message": "Transfers cannot be drawn",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
