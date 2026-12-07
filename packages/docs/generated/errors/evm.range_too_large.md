# `evm.range_too_large`

<!-- Generated from code by snapfzz-docs 0.1.5 (packages/docs). Do not edit: run `bun run docs:build`. -->

**The block range is too large for one job.**

One export covers at most 5,000,000 blocks and at most 800 node requests. The `to_block` must not be before `from_block`.

## What to do

Export the range in several jobs, or narrow it with the contract address.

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
    "code": "evm.range_too_large",
    "docs": "https://snapfzz.com/docs/errors/evm.range_too_large",
    "fix": "Export the range in several jobs, or narrow it with the contract address.",
    "message": "The block range is too large for one job",
    "request_id": "req_0190…",
    "retryable": false,
    "type": "invalid_input"
  }
}
```
