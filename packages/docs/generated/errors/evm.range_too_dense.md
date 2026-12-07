# `evm.range_too_dense`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The node refuses even a one-block range.**

The node keeps answering that the result is too large, even for a single block, or the export would need more than 800 node requests.

## What to do

Use a node plan that allows larger results, or split the export by contract address.

## Details

| | |
|---|---|
| Type | `upstream_unavailable` |
| HTTP status | 503 |
| Retry unchanged | no |
| Credits used | none |
| Raised by | evm |
| Since | 0.1.0 |

## Example

```json
{
  "error": {
    "code": "evm.range_too_dense",
    "docs": "https://snapfzz.com/docs/errors/evm.range_too_dense",
    "fix": "Use a node plan that allows larger results, or split the export by contract address.",
    "message": "The node refuses even a one-block range",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "upstream_unavailable"
  }
}
```
