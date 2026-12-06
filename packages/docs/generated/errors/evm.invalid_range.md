# `evm.invalid_range`

<!-- Generated from code by snapfzz-docs 0.1.3 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The price range is not valid.**

The lower price must be above zero and below the upper price.

## What to do

Send a positive `lower` and an `upper` above it, in the same price unit as the series.

## Details

| | |
|---|---|
| Type | `invalid_input` |
| HTTP status | 400 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | evm |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "evm.invalid_range",
    "docs": "https://snapfzz.com/docs/errors/evm.invalid_range",
    "fix": "Send a positive `lower` and an `upper` above it, in the same price unit as the series.",
    "message": "The price range is not valid",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
